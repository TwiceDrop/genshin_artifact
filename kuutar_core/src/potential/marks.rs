//! Static equipment marks. The input contains either a fixed template or
//! the character's unmodified weights and the facts for selecting its rules.
mod rules;
use crate::{error::finite, Failure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use Stat::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Stat {
    Atk,
    AtkPlus,
    Def,
    DefPlus,
    Hp,
    HpPlus,
    Cpct,
    Cdmg,
    Mastery,
    Recharge,
    Dmg,
    Phy,
    Heal,
    Pyro,
    Hydro,
    Anemo,
    Electro,
    Dendro,
    Cryo,
    Geo,
}

const SCALED: [Stat; 13] = [
    Atk, AtkPlus, Def, DefPlus, Hp, HpPlus, Cpct, Cdmg, Mastery, Recharge, Dmg, Phy, Heal,
];
const SUBS: [Stat; 10] = [
    Atk, AtkPlus, Def, DefPlus, Hp, HpPlus, Mastery, Recharge, Cpct, Cdmg,
];
const MAINS: [&[Stat]; 5] = [
    &[HpPlus],
    &[AtkPlus],
    &[Atk, Def, Hp, Mastery, Recharge],
    &[Atk, Def, Hp, Mastery, Dmg, Phy],
    &[Atk, Def, Hp, Mastery, Heal, Cpct, Cdmg],
];

impl Stat {
    fn unit(self) -> f64 {
        3.885
            * match self {
                Atk | Hp | Dmg => 1.5,
                AtkPlus => 5.,
                Def | Phy => 1.875,
                DefPlus | Mastery => 6.,
                HpPlus => 76.875,
                Cpct => 1.,
                Cdmg => 2.,
                Recharge => 1. / 0.6,
                Heal => 1.5 / 1.3,
                _ => unreachable!("element goblet maps to dmg before normalization"),
            }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Base {
    atk: f64,
    hp: f64,
    def: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile {
    weights: BTreeMap<Stat, f64>,
    base: Base,
    element: Option<Stat>,
    all_elements: bool,
    rule: Option<rules::Rule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Item {
    pos: usize,
    main: (Stat, f64),
    // Preserve the on-screen order through both JSON transports.
    subs: Vec<(Stat, f64)>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Query {
    Build {
        profile: Profile,
        items: Vec<Item>,
    },
    Inventory {
        entries: Vec<(Item, Profile)>,
    },
    Ranking {
        item: Item,
        groups: Vec<Vec<(String, Profile)>>,
    },
}

#[derive(Clone, Copy, Default)]
struct Rate {
    weight: f64,
    coefficient: f64,
    normalized: f64,
}

impl Profile {
    fn rates(&self) -> [Rate; Geo as usize + 1] {
        let mut rates = [Rate::default(); Geo as usize + 1];
        for stat in SCALED {
            let (key, base) = match stat {
                AtkPlus => (Atk, Some(self.base.atk + 520.)),
                DefPlus => (Def, Some(self.base.def)),
                HpPlus => (Hp, Some(self.base.hp)),
                _ => (stat, None),
            };
            let Some(&weight) = self.weights.get(&key) else {
                continue;
            };
            let mut coefficient = weight / key.unit();
            if let Some(base) = base {
                coefficient = coefficient * 100. / base;
            }
            rates[stat as usize] = Rate {
                weight,
                coefficient,
                normalized: coefficient * stat.unit(),
            };
        }
        rates
    }

    fn score(&self, item: &Item, details: bool) -> Result<Mark> {
        let pos = item.pos;
        let choices = MAINS
            .get(pos)
            .ok_or_else(|| Failure::unsupported("item.pos", pos))?;
        let rates = self.rates();
        let rate = |stat: Stat| rates[stat as usize];
        // At equal weight the published scorer takes the last main in the
        // ordered list. A main stat cannot occupy a substat slot too.
        let best = choices
            .iter()
            .copied()
            .filter(|&k| pos < 2 || rate(k).weight != 0.)
            .max_by(|&a, &b| rate(a).normalized.total_cmp(&rate(b).normalized));
        let main_weight = if pos < 2 {
            0.
        } else {
            best.map_or(0., |k| rate(k).normalized)
        };
        let mut subs = SUBS.map(|key| {
            if Some(key) == best {
                0.
            } else {
                rate(key).normalized
            }
        });
        subs.sort_by(|a, b| b.total_cmp(a));
        let limit = main_weight * 2. + (6. * subs[0] + subs[1] + subs[2] + subs[3]);
        let mut factor = 1.;
        let mut main = 0.;
        if pos >= 2 {
            let (mut key, value) = item.main;
            if key != Recharge {
                if pos == 3 && (self.all_elements || Some(key) == self.element) {
                    key = Dmg;
                }
                let weight = rate(key).weight;
                if main_weight > 0. && !(matches!(key, Atk | Hp | Def) && weight >= 75.) {
                    factor = (weight / main_weight).clamp(0., 1.);
                }
            }
            main = rate(key).coefficient * value / 4.;
        }
        let scaled = |value: f64| {
            if limit == 0. {
                0.
            } else {
                value * (1. + factor) / 2. / limit * 66.
            }
        };
        let mut value = main;
        let mut parts = Vec::new();
        for &(key, amount) in &item.subs {
            let delta = rate(key).coefficient * amount;
            value += delta;
            if details {
                parts.push(rounded(scaled(main + delta) - scaled(main))?);
            }
        }
        let raw = scaled(value);
        Ok(Mark {
            pos,
            score: rounded(raw)?,
            grade: grade(raw),
            main: rounded(scaled(main))?,
            subs: parts,
        })
    }
}

fn rounded(value: f64) -> Result<f64> {
    finite("artifact_marks", "score", (value * 10.).round() / 10.)
}
fn grade(score: f64) -> &'static str {
    ["D", "C", "B", "A", "S", "SS", "SSS", "ACE", "MAX"][((score / 7.) as usize).min(8)]
}

#[derive(Serialize)]
struct Mark {
    pos: usize,
    score: f64,
    grade: &'static str,
    main: f64,
    subs: Vec<f64>,
}
#[derive(Serialize)]
struct Entry<T> {
    #[serde(flatten)]
    key: T,
    score: f64,
    grade: &'static str,
}
#[derive(Serialize)]
struct Name<'a> {
    name: &'a str,
}
#[derive(Serialize)]
struct Index {
    index: usize,
}

pub(crate) fn evaluate(query: &Query) -> Result<Value> {
    match query {
        Query::Build { profile, items } => {
            let (profile, title) = profile.resolve();
            let mut artifacts = Vec::with_capacity(items.len());
            let mut slots = 0u8;
            let mut total = 0.;
            for (i, item) in items.iter().enumerate() {
                let mark = profile
                    .score(item, true)
                    .map_err(|e| e.at(format!("items[{i}]")))?;
                slots |= 1 << mark.pos;
                total += mark.score;
                artifacts.push(mark);
            }
            let total = rounded(total)?;
            let complete = items.len() == 5 && slots == 0b11111;
            let mut build = json!({"artifacts":artifacts,"total":total,"average":rounded(total/5.)?,
                "grade":complete.then(||grade(total/5.)),"count":items.len(),"complete":complete});
            if let Some(title) = title {
                build["title"] = title.into();
            }
            Ok(build)
        }
        Query::Inventory { entries } => {
            let mut rows = Vec::with_capacity(entries.len());
            for (index, (item, profile)) in entries.iter().enumerate() {
                let (profile, _) = profile.resolve();
                let score = profile
                    .score(item, false)
                    .map_err(|e| e.at(format!("entries[{index}]")))?
                    .score;
                rows.push(Entry {
                    key: Index { index },
                    score,
                    grade: grade(score),
                });
            }
            rows.sort_by(|a, b| b.score.total_cmp(&a.score));
            Ok(json!(rows))
        }
        Query::Ranking { item, groups } => {
            let mut rows = Vec::with_capacity(groups.len());
            for (i, variants) in groups.iter().enumerate() {
                let mut best: Option<Entry<Name>> = None;
                for (name, profile) in variants {
                    let (profile, _) = profile.resolve();
                    let score = profile
                        .score(item, false)
                        .map_err(|e| e.at(format!("groups[{i}].{name}")))?
                        .score;
                    if best.as_ref().is_none_or(|old| old.score < score) {
                        best = Some(Entry {
                            key: Name { name },
                            score,
                            grade: grade(score),
                        });
                    }
                }
                rows.push(
                    best.ok_or_else(|| Failure::unsupported(format!("groups[{i}]"), "empty"))?,
                );
            }
            rows.sort_by(|a, b| b.score.total_cmp(&a.score));
            let count = rows.len().div_ceil(2);
            let score = if count == 0 {
                0.
            } else {
                rounded(rows[..count].iter().map(|r| r.score).sum::<f64>() / count as f64)?
            };
            Ok(json!({"score":score,"grade":grade(score),"characters":rows}))
        }
    }
}
