//! Potential and theoretical-set sampling use the same roll table and
//! exclusion weights. Static recommendations have their own normalization.
pub(crate) mod marks;
mod rank;
mod theoretical;
pub(crate) use rank::rank;
pub(crate) use theoretical::theoretical;

use crate::{
    error::finite,
    input::{Artifact, Config},
    panel::{
        affix,
        Stat::{self, *},
    },
    Failure, Result,
};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
enum Name {
    ArtifactEff,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Function {
    name: Name,
    config: Value,
}

// The constants match the four displayed roll tiers in
// src/constants/artifact.ts. Attribute scores use the highest tier as one.
struct Roll {
    stat: Stat,
    key: &'static str,
    frequency: u32,
    low: [f64; 4],
    high: [f64; 4],
}

const ROLLS: [Roll; 10] = [
    Roll {
        stat: HPFixed,
        key: "hp",
        frequency: 150,
        low: [167., 191., 215., 239.],
        high: [209., 239., 269., 299.],
    },
    Roll {
        stat: HPPercentage,
        key: "hp_p",
        frequency: 100,
        low: [0.033, 0.037, 0.042, 0.047],
        high: [0.041, 0.047, 0.053, 0.058],
    },
    Roll {
        stat: ATKFixed,
        key: "atk",
        frequency: 150,
        low: [11., 12., 14., 16.],
        high: [14., 16., 18., 19.],
    },
    Roll {
        stat: ATKPercentage,
        key: "atk_p",
        frequency: 100,
        low: [0.033, 0.037, 0.042, 0.047],
        high: [0.041, 0.047, 0.053, 0.058],
    },
    Roll {
        stat: DEFFixed,
        key: "def",
        frequency: 150,
        low: [13., 15., 17., 19.],
        high: [16., 19., 21., 23.],
    },
    Roll {
        stat: DEFPercentage,
        key: "def_p",
        frequency: 100,
        low: [0.041, 0.047, 0.053, 0.058],
        high: [0.051, 0.058, 0.066, 0.073],
    },
    Roll {
        stat: CriticalRate,
        key: "critical",
        frequency: 75,
        low: [0.022, 0.025, 0.028, 0.031],
        high: [0.027, 0.031, 0.035, 0.039],
    },
    Roll {
        stat: CriticalDamage,
        key: "critical_damage",
        frequency: 75,
        low: [0.044, 0.050, 0.056, 0.062],
        high: [0.054, 0.062, 0.070, 0.078],
    },
    Roll {
        stat: ElementalMastery,
        key: "elemental_mastery",
        frequency: 100,
        low: [13., 15., 17., 19.],
        high: [16., 19., 21., 23.],
    },
    Roll {
        stat: Recharge,
        key: "recharge",
        frequency: 100,
        low: [0.036, 0.041, 0.047, 0.052],
        high: [0.045, 0.052, 0.058, 0.065],
    },
];

fn position(stat: Stat) -> Option<usize> {
    ROLLS.iter().position(|r| r.stat == stat)
}

pub(crate) fn displayed_rolls(stat: Stat) -> Option<[f64; 4]> {
    position(stat).map(|i| ROLLS[i].high)
}

fn blocked(stat: Stat) -> u16 {
    position(stat).map_or(0, |i| 1 << i)
}

fn remaining(mask: u16) -> impl Iterator<Item = (usize, u32)> {
    ROLLS
        .iter()
        .enumerate()
        .filter(move |(i, _)| mask & (1 << i) == 0)
        .map(|(i, r)| (i, r.frequency))
}

impl Function {
    fn weights(&self) -> Result<[f64; 10]> {
        let Name::ArtifactEff = self.name;
        let mut weights = [0.; 10];
        if self.config == "NoConfig" {
            return Ok(weights);
        }
        let keys = ROLLS
            .iter()
            .flat_map(|r| [format!("{}_use", r.key), format!("{}_weight", r.key)])
            .collect::<Vec<_>>();
        let names = keys.iter().map(String::as_str).collect::<Vec<_>>();
        let config = Config::read(&self.config, "ArtifactEff", "pf.config", &names)?;
        for (w, pair) in weights.iter_mut().zip(keys.chunks_exact(2)) {
            let weight = config.number(&pair[1])?;
            if config.flag(&pair[0])? {
                *w = weight;
            }
        }
        Ok(weights)
    }
}

struct Potential {
    weights: [f64; 10],
    maxima: [f64; 10],
    mean: [f64; 10],
}

impl Potential {
    fn new(weights: [f64; 10], five: bool) -> Self {
        let rows = ROLLS.each_ref().map(|r| if five { r.high } else { r.low });
        let maxima = rows.map(|r| r[3]);
        let mean =
            std::array::from_fn(|i| rows[i].iter().sum::<f64>() / 4. / maxima[i] * weights[i]);
        Self {
            weights,
            maxima,
            mean,
        }
    }

    // Each future roll contributes linearly. Only newly revealed names
    // change the pool for the next roll, so branch on those names alone.
    fn future(&self, mask: u16, known: usize, mean_sum: f64, left: u8) -> f64 {
        if left == 0 {
            return 0.;
        }
        if known == 4 {
            return mean_sum * (left as f64 / 4.);
        }
        let total = remaining(mask).map(|(_, n)| n).sum::<u32>() as f64;
        remaining(mask)
            .map(|(i, n)| {
                let gain = self.mean[i];
                let next = self.future(mask | 1 << i, known + 1, mean_sum + gain, left - 1);
                (gain + next) * (n as f64 / total)
            })
            .sum()
    }

    fn score(&self, item: &Artifact) -> Result<f64> {
        let cap = match item.star {
            5 => 20,
            4 => 16,
            1..=3 => 12,
            other => return Err(Failure::unsupported("star", other)),
        };
        if item.level > cap {
            return Err(Failure::unsupported("level", item.level));
        }
        if item.sub_stats.len() > 4 {
            return Err(Failure::unsupported(
                "sub_stats.length",
                item.sub_stats.len(),
            ));
        }
        let mut mask = blocked(affix(&item.main_stat.0)?);
        let mut counts = [0.; 10];
        let mut mean = 0.;
        for (key, value) in &item.sub_stats {
            let i = position(affix(key)?).ok_or_else(|| Failure::unsupported("sub_stats", key))?;
            counts[i] += value / self.maxima[i];
            mean += self.mean[i];
            mask |= 1 << i;
        }
        // Use the published score's ATK, HP, DEF, CR, CD, EM, ER order.
        // Reordering the same substats must not split ties.
        let existing = [2, 3, 0, 1, 4, 5, 6, 7, 8, 9]
            .into_iter()
            .map(|i| counts[i] * self.weights[i])
            .sum::<f64>();
        Ok(existing + self.future(mask, item.sub_stats.len(), mean, cap / 4 - item.level / 4))
    }
}

fn ranked(items: &[Artifact], score: impl Fn(&Artifact) -> Result<f64>) -> Result<Value> {
    let mut rows = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let value = score(item)
            .and_then(|v| finite("rank", "score", v))
            .map_err(|e| e.at(format!("inventory[{i}]")))?;
        rows.push((item.id, value));
    }
    rows.sort_by(|a, b| b.1.partial_cmp(&a.1).expect("finite score"));
    Ok(json!(rows))
}

pub(crate) fn evaluate(items: &[Artifact], pf: &Function) -> Result<Value> {
    let weights = pf.weights()?;
    let five = Potential::new(weights, true);
    let lower = Potential::new(weights, false);
    ranked(items, |item| {
        if item.star == 5 {
            five.score(item)
        } else {
            lower.score(item)
        }
    })
}
