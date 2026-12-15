use crate::{timeline::Element, Failure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashSet;

#[derive(PartialEq, Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub character: Character,
    pub weapon: Weapon,
    pub artifacts: Vec<Artifact>,
    pub buffs: Vec<Buff>,
    pub team_effects: Option<TeamEffects>,
    pub enemy: Option<Enemy>,
    #[serde(alias = "artifacts_config")]
    pub artifact_config: Option<Value>,
}

#[derive(PartialEq, Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TeamEffects {
    pub recipient_on_field: Option<bool>,
    pub on_field: Option<bool>,
}

#[derive(PartialEq, Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    pub name: String,
    pub level: u8,
    pub ascend: bool,
    pub constellation: u8,
    /// Same zero-based talent indices as characterInterface.
    pub skill1: usize,
    pub skill2: usize,
    pub skill3: usize,
    pub params: Value,
    #[serde(default)]
    pub resonated_elements: Vec<Element>,
}

impl Character {
    pub fn talent1(&self) -> bool {
        self.level > 20 || self.level == 20 && self.ascend
    }
    pub fn talent2(&self) -> bool {
        self.level > 60 || self.level == 60 && self.ascend
    }
}

#[derive(PartialEq, Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub name: String,
    pub level: u8,
    pub ascend: bool,
    pub refine: u8,
    pub params: Value,
}

#[derive(PartialEq, Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub index: usize,
    pub config: Value,
}

#[derive(PartialEq, Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Buff {
    pub name: String,
    pub config: Value,
    pub lock: Option<bool>,
    pub source: Option<String>,
    pub recipient: Option<String>,
}

#[derive(Debug, Copy, Clone, Deserialize, Serialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Slot {
    Flower,
    Feather,
    Sand,
    Goblet,
    Head,
}

pub type Roll = (String, f64);

#[derive(PartialEq, Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub id: u64,
    pub slot: Slot,
    pub set_name: String,
    pub level: u8,
    pub star: u8,
    pub main_stat: Roll,
    pub sub_stats: Vec<Roll>,
}

#[derive(PartialEq, Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enemy {
    pub level: Option<u32>,
    pub pyro_res: Option<f64>,
    pub hydro_res: Option<f64>,
    pub cryo_res: Option<f64>,
    pub electro_res: Option<f64>,
    pub anemo_res: Option<f64>,
    pub dendro_res: Option<f64>,
    pub geo_res: Option<f64>,
    pub physical_res: Option<f64>,
}

impl Input {
    // As in enemy-interface.mjs, omitted enemy fields mean Lv90 and 10% resistance.
    pub fn enemy_level(&self) -> f64 {
        self.enemy.and_then(|e| e.level).unwrap_or(90) as f64
    }

    pub fn resistance(&self, element: Element) -> f64 {
        use Element::*;
        self.enemy
            .and_then(|e| match element {
                Pyro => e.pyro_res,
                Hydro => e.hydro_res,
                Cryo => e.cryo_res,
                Electro => e.electro_res,
                Anemo => e.anemo_res,
                Geo => e.geo_res,
                Dendro => e.dendro_res,
                Physical => e.physical_res,
            })
            .unwrap_or(0.1)
    }

    pub fn validate(&self) -> Result<()> {
        let c = &self.character;
        let w = &self.weapon;
        if c.resonated_elements.contains(&Element::Physical) {
            return Err(Failure::unsupported(
                "character.resonated_elements",
                "Physical",
            ));
        }
        for (field, n, allowed) in [
            ("character.level", c.level as usize, 1..=100),
            ("character.constellation", c.constellation as usize, 0..=6),
            ("character.skill1", c.skill1, 0..=14),
            ("character.skill2", c.skill2, 0..=14),
            ("character.skill3", c.skill3, 0..=14),
            ("weapon.level", w.level as usize, 1..=90),
            ("weapon.refine", w.refine as usize, 1..=5),
            (
                "enemy.level",
                self.enemy_level() as usize,
                1..=i32::MAX as usize,
            ),
        ] {
            if !allowed.contains(&n) {
                return Err(Failure::new(
                    "input",
                    field,
                    format!("{n} outside {allowed:?}"),
                ));
            }
        }
        for (field, level, ascend) in [
            ("character.ascend", c.level, c.ascend),
            ("weapon.ascend", w.level, w.ascend),
        ] {
            if ascend && !matches!(level, 20 | 40 | 50 | 60 | 70 | 80) {
                return Err(Failure::new(
                    "input",
                    field,
                    format!("cannot ascend at level {level}"),
                ));
            }
        }
        if let Some(cfg) = &self.artifact_config {
            if !cfg.is_object() {
                return Err(Failure::unsupported("artifact_config", cfg));
            }
        }
        let mut slots = HashSet::new();
        for a in &self.artifacts {
            if !slots.insert(a.slot) {
                return Err(Failure::new(
                    "input",
                    "artifacts.slot",
                    format!("duplicate {:?}", a.slot),
                ));
            }
        }
        Ok(())
    }
}

/// Configs are externally tagged, as in the existing single-character inputs.
/// Unknown fields must not disappear when reading a supported subset.
pub(crate) struct Config<'a> {
    pub fields: &'a Map<String, Value>,
    path: String,
}

impl<'a> Config<'a> {
    pub fn read(value: &'a Value, name: &str, path: &str, fields: &[&str]) -> Result<Self> {
        let config = value
            .as_object()
            .filter(|outer| outer.len() == 1)
            .and_then(|outer| outer.get(name))
            .and_then(Value::as_object)
            .ok_or_else(|| Failure::new("input", path, format!("expected {name} configuration")))?;
        if let Some(unused) = config.keys().find(|k| !fields.contains(&k.as_str())) {
            return Err(Failure::unsupported(
                format!("{path}.{name}.{unused}"),
                &config[unused],
            ));
        }
        Ok(Self {
            fields: config,
            path: format!("{path}.{name}"),
        })
    }

    pub fn number(&self, key: &str) -> Result<f64> {
        self.fields.get(key).and_then(Value::as_f64).ok_or_else(|| {
            Failure::new("input", format!("{}.{key}", self.path), "expected a number")
        })
    }
    pub fn flag(&self, key: &str) -> Result<bool> {
        self.fields
            .get(key)
            .and_then(Value::as_bool)
            .ok_or_else(|| {
                Failure::new(
                    "input",
                    format!("{}.{key}", self.path),
                    "expected a boolean",
                )
            })
    }
}
