//! Compile the character card once per search. Candidate and interval checks
//! use the same displayed totals, without allocating source rows per build.
use super::{catalog, panel, Character, Equipment, Weapon};
use crate::{
    equipment::SetName,
    input::Input,
    panel::{affix, Piece, Stat},
    search::filters::{Bounds, Metric},
    Result,
};
use std::collections::BTreeMap;

type Totals = [f64; 7];

pub(super) const STATS: [(Metric, &str); 7] = [
    (Metric::Hp, "hp"),
    (Metric::Atk, "atk"),
    (Metric::Def, "def"),
    (Metric::ElementalMastery, "elemental_mastery"),
    (Metric::Recharge, "recharge"),
    (Metric::Critical, "critical"),
    (Metric::CriticalDamage, "critical_damage"),
];

pub(crate) struct Ranges<'a> {
    bounds: &'a BTreeMap<Metric, Bounds>,
    base: Totals,
    rolls: [(usize, f64); Stat::PhysicalBonus as usize + 1],
    sets: Vec<Vec<(usize, usize, f64)>>,
}

impl<'a> Ranges<'a> {
    pub fn prepare(input: &Input, bounds: &'a BTreeMap<Metric, Bounds>) -> Result<Self> {
        let c = &input.character;
        let w = &input.weapon;
        let equipment = Equipment {
            character: Character {
                name: c.name.clone(),
                level: c.level,
                ascend: Some(c.ascend),
                constellation: Some(c.constellation),
            },
            weapon: Weapon {
                name: w.name.clone(),
                level: w.level,
                ascend: Some(w.ascend),
                refine: Some(w.refine.into()),
            },
            artifacts: vec![],
        };
        let card = panel::build(&equipment, None, panel::Subs::Shown)?;
        let mut base = [0.; 7];
        for (metric, key) in STATS {
            base[metric as usize] = card.total(key)?;
        }
        let index = |key| {
            STATS
                .iter()
                .find(|(_, k)| *k == key)
                .map(|(m, _)| *m as usize)
        };
        let mut rolls = [(0, 0.); Stat::PhysicalBonus as usize + 1];
        for name in [
            "HPFixed",
            "HPPercentage",
            "ATKFixed",
            "ATKPercentage",
            "DEFFixed",
            "DEFPercentage",
            "ElementalMastery",
            "Recharge",
            "CriticalRate",
            "CriticalDamage",
        ] {
            let (key, factor) = card.substat(name)?;
            rolls[affix(name)? as usize] = (index(key).unwrap(), factor);
        }
        let mut sets = Vec::new();
        for (name, bonuses) in &catalog().sets {
            let SetName::Known(id) = SetName::from(name.as_str()) else {
                continue;
            };
            let id = id as usize;
            if sets.len() <= id {
                sets.resize_with(id + 1, Vec::new);
            }
            for bonus in bonuses {
                for (stat, amount) in &bonus.stats {
                    let (key, factor) = card.substat(stat)?;
                    if let Some(i) = index(key) {
                        sets[id].push((bonus.pieces, i, amount * factor));
                    }
                }
            }
        }
        Ok(Self {
            bounds,
            base,
            rolls,
            sets,
        })
    }

    pub fn needs_intervals(&self) -> bool {
        self.bounds.iter().any(|(&metric, range)| {
            range.max.is_some() || range.min.is_some_and(|n| n > self.base[metric as usize])
        })
    }

    pub fn totals(&self, gear: &[&Piece]) -> Totals {
        let mut totals = [0.; 7];
        for piece in gear {
            for &(stat, value) in &piece.rolls {
                let (index, factor) = self.rolls[stat as usize];
                totals[index] += factor * value;
            }
        }
        for (value, base) in totals.iter_mut().zip(self.base) {
            *value += base;
        }
        // Apply fixed bonuses at the first slot of each set, as in panel::build.
        for (slot, piece) in gear.iter().enumerate() {
            let SetName::Known(id) = piece.set else {
                continue;
            };
            let bonuses = &self.sets[id as usize];
            if bonuses.is_empty() || gear[..slot].iter().any(|p| p.set == piece.set) {
                continue;
            }
            let count = 1 + gear[slot + 1..]
                .iter()
                .filter(|p| p.set == piece.set)
                .count();
            for &(needed, index, value) in bonuses {
                if count >= needed {
                    totals[index] += value;
                }
            }
        }
        totals
    }

    pub fn accepts(&self, gear: &[&Piece]) -> bool {
        let totals = self.totals(gear);
        self.intersects(&totals, &totals)
    }

    pub fn display_totals(&self, gear: &[&Piece]) -> BTreeMap<&'static str, f64> {
        let totals = self.totals(gear);
        STATS.map(|(metric, key)| (key, totals[metric as usize])).into()
    }

    fn shown(metric: Metric, values: &Totals) -> f64 {
        // Match attributeComparison's integer / one-decimal display, then
        // convert percent inputs back to ratios just like PanelRangeFields.
        let value = values[metric as usize];
        match metric {
            Metric::Critical | Metric::CriticalDamage | Metric::Recharge => {
                let percent = value * 100.;
                let tenths = percent * 10.;
                // JS toFixed rounds the exact decimal expansion of percent.
                // Multiplication can otherwise turn a near tie into a tie.
                let rounded = if tenths.fract().abs() == 0.5
                    && percent.mul_add(10., -tenths) * tenths.signum() < 0.
                {
                    tenths.trunc()
                } else {
                    tenths.round()
                };
                rounded / 10. / 100.
            }
            _ => value.round(),
        }
    }

    // Only used to steer local moves before the first feasible team.
    pub fn penalty(&self, gear: &[&Piece]) -> f64 {
        let totals = self.totals(gear);
        self.bounds.iter().map(|(&metric, range)| {
            let value = Self::shown(metric, &totals);
            let low = range.min.map_or(0., |min| (min - value).max(0.));
            let high = range.max.map_or(0., |max| (value - max).max(0.));
            low * low + high * high
        }).sum()
    }

    pub fn intersects(&self, lo: &Totals, hi: &Totals) -> bool {
        self.bounds.iter().all(|(&metric, range)| {
            range.min.is_none_or(|min| Self::shown(metric, hi) >= min)
                && range.max.is_none_or(|max| Self::shown(metric, lo) <= max)
        })
    }
}
