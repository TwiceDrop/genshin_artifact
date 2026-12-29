//! The in-game roster uses its own unrounded growth curves and direct stats.
//! It intentionally does not equip a combat Loadout or apply party buffs.
mod panel;
pub(crate) mod ranges;
mod rolls;

use crate::{input::Roll, Failure, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::OnceLock};

type Stats = BTreeMap<String, f64>;
type Table<T> = BTreeMap<String, T>;

#[derive(Deserialize)]
struct Growth {
    growth: Table<(f64, String)>,
    promotion: Table<Vec<f64>>,
}
#[derive(Deserialize)]
struct Fixed {
    ascension: Option<usize>,
    constellation: Option<u8>,
    stats: Stats,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Unit {
    #[serde(flatten)]
    base: Growth,
    base_elemental_mastery: Option<f64>,
    fixed: Vec<Fixed>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Arm {
    #[serde(flatten)]
    base: Growth,
    max_level: u8,
    passive: Vec<Stats>,
}
#[derive(Deserialize)]
struct SetBonus {
    pieces: usize,
    stats: Stats,
    label: String,
}
#[derive(Deserialize)]
struct Catalog {
    curves: Table<Vec<f64>>,
    characters: Table<Unit>,
    weapons: Table<Arm>,
    sets: Table<Vec<SetBonus>>,
    tiers: BTreeMap<u8, Table<Vec<f64>>>,
}
fn catalog() -> &'static Catalog {
    static TABLE: OnceLock<Catalog> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("tables.json")).expect("roster display data")
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Character {
    name: String,
    level: u8,
    ascend: Option<bool>,
    constellation: Option<u8>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Weapon {
    name: String,
    level: u8,
    ascend: Option<bool>,
    refine: Option<usize>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifact {
    set_name: String,
    star: Option<u8>,
    level: Option<u8>,
    main_stat: Roll,
    sub_stats: Vec<Roll>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Equipment {
    character: Character,
    weapon: Weapon,
    artifacts: Vec<Artifact>,
}
type Sources = Vec<Vec<String>>;
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Query {
    BuildTotals {
        builds: Vec<Equipment>,
    },
    Panel {
        equipment: Equipment,
        sources: Option<Sources>,
    },
    Weapons {
        weapons: Vec<Weapon>,
    },
    Compare {
        equipment: Equipment,
        targets: Table<Option<f64>>,
    },
    Export {
        equipment: Equipment,
    },
}

impl Growth {
    fn values(&self, level: u8, ascend: Option<bool>) -> Result<(Stats, usize)> {
        if !(1..=100).contains(&level) {
            return Err(Failure::unsupported("level", level));
        }
        let stage = [20, 40, 50, 60, 70, 80]
            .partition_point(|&n| level > n || level == n && ascend == Some(true));
        let mut values = Stats::new();
        for (prop, (initial, curve)) in &self.growth {
            values.insert(
                prop.clone(),
                initial * catalog().curves[curve][level as usize - 1],
            );
        }
        for (prop, stages) in &self.promotion {
            *values.entry(prop.clone()).or_default() += stages[stage.min(stages.len() - 1)];
        }
        Ok((values, stage))
    }
}
impl Weapon {
    fn base(&self) -> Result<(&'static Arm, Stats)> {
        let entry = catalog()
            .weapons
            .get(&self.name)
            .ok_or_else(|| Failure::unsupported("weapon.name", &self.name))?;
        let (stats, _) = entry
            .base
            .values(self.level.min(entry.max_level), self.ascend)
            .map_err(|e| e.at("weapon"))?;
        Ok((entry, stats))
    }
}

pub(crate) fn evaluate(query: &Query) -> Result<Value> {
    match query {
        Query::BuildTotals { builds } => {
            // Project the same character cards as the detail view in one host request.
            let rows = builds.iter().enumerate().map(|(i, gear)| {
                let card = panel::build(gear, None, panel::Subs::Shown)
                    .map_err(|e| e.at(format!("builds[{i}]")))?;
                ranges::STATS.iter().map(|&(_, key)| Ok((key, card.total(key)?)))
                    .collect::<Result<BTreeMap<_, _>>>()
            }).collect::<Result<Vec<_>>>()?;
            Ok(json!(rows))
        }
        Query::Weapons { weapons } => {
            let rows = weapons
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    w.base()
                        .map(|(_, s)| s)
                        .map_err(|e| e.at(format!("weapons[{i}]")))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(json!(rows))
        }
        Query::Panel { equipment, sources } => {
            panel::build(equipment, sources.as_ref(), panel::Subs::Shown)?.output()
        }
        Query::Export { equipment } => panel::build(equipment, None, panel::Subs::Unique)?.output(),
        Query::Compare { equipment, targets } => rolls::compare(equipment, targets),
    }
}
