//! Only the skill data are static. Gear, talent unlocks and reactions are
//! evaluated from the request. Table indices match saved skill selections.
use crate::{input::Character, panel::Stat, timeline::Element, Failure, Result};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Deserialize)]
pub struct Book {
    pub element: Element,
    pub params: Vec<Field>,
    pub options: Vec<Field>,
    pub rows: Vec<Row>,
}

#[derive(Deserialize)]
pub struct Field {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    value: Value,
    implicit: Option<Value>,
    min: Option<f64>,
    max: Option<f64>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Term {
    Constant(f64),
    Curve { talent: usize, values: [f64; 15] },
}
impl Default for Term {
    fn default() -> Self {
        Self::Constant(0.)
    }
}
impl Term {
    pub fn at(&self, c: &Character) -> f64 {
        match self {
            Self::Constant(x) => *x,
            Self::Curve { talent, values } => values[[c.skill1, c.skill2, c.skill3][talent - 1]],
        }
    }
}

#[derive(Deserialize)]
pub struct Row {
    pub index: usize,
    pub name: String,
    pub element: Element,
    pub category: Stat,
    pub kind: String,
    #[serde(default)]
    pub atk_ratio: Term,
    #[serde(default)]
    pub hp_ratio: Term,
    #[serde(default)]
    pub def_ratio: Term,
    #[serde(default)]
    pub em_ratio: Term,
    #[serde(default)]
    pub extra_damage: Term,
    #[serde(default)]
    pub direct_stellarconduct_ratio: Term,
    #[serde(default)]
    pub direct_moonelectro_ratio: Term,
    #[serde(default)]
    pub direct_mooncrystallize_ratio: Term,
    #[serde(default)]
    pub direct_moonbloom_ratio: Term,
    #[serde(default)]
    pub direct: Vec<String>,
    pub infused: Option<Term>,
}

pub fn book(name: &str) -> Result<&'static Book> {
    static BOOKS: OnceLock<HashMap<String, Book>> = OnceLock::new();
    BOOKS
        .get_or_init(|| {
            serde_json::from_str(include_str!("tables.json")).expect("bundled talent data")
        })
        .get(name)
        .ok_or_else(|| Failure::unsupported("character.name", name))
}

impl Book {
    pub fn row(&'static self, index: usize) -> Result<&'static Row> {
        self.rows
            .get(index)
            .filter(|s| s.index == index)
            .ok_or_else(|| Failure::unsupported("skill.index", index))
    }
    pub fn index(&self, token: &str) -> Result<usize> {
        self.rows
            .iter()
            .find(|s| s.name == token)
            .map(|r| r.index)
            .ok_or_else(|| Failure::unsupported("skill", token))
    }
}

pub struct Fields<'a> {
    fields: &'static [Field],
    config: Option<&'a serde_json::Map<String, Value>>,
}

impl<'a> Fields<'a> {
    pub fn read(name: &str, raw: &'a Value, fields: &'static [Field], path: &str) -> Result<Self> {
        let config = if raw == "NoConfig" {
            None
        } else {
            let opts = raw
                .as_object()
                .filter(|o| o.len() == 1)
                .and_then(|o| o.get(name))
                .and_then(Value::as_object)
                .ok_or_else(|| Failure::unsupported(path, raw))?;
            for (k, v) in opts {
                let field = fields
                    .iter()
                    .find(|f| f.name == *k)
                    .ok_or_else(|| Failure::unsupported(format!("{path}.{name}.{k}"), v))?;
                let ok = if field.kind == "bool" {
                    v.is_boolean()
                } else {
                    v.as_f64().is_some_and(|x| {
                        (field.kind == "float" || x.fract() == 0.)
                            && field.min.is_none_or(|min| x >= min)
                            && field.max.is_none_or(|max| x <= max)
                    })
                };
                if !ok {
                    return Err(Failure::unsupported(format!("{path}.{name}.{k}"), v));
                }
            }
            Some(opts)
        };
        Ok(Self { fields, config })
    }
    // A bare declaration selects NoConfig. Partially specified editor
    // configurations use the declared editor values for omitted fields.
    fn get(&self, key: &str) -> &Value {
        self.config.and_then(|v| v.get(key)).unwrap_or_else(|| {
            let field = self
                .fields
                .iter()
                .find(|f| f.name == key)
                .expect("skill field in catalog");
            match (&self.config, &field.implicit) {
                (None, Some(v)) => v,
                _ => &field.value,
            }
        })
    }
    pub fn n(&self, key: &str) -> f64 {
        self.get(key).as_f64().expect("numeric skill field")
    }
    pub fn flag(&self, key: &str) -> bool {
        self.get(key).as_bool().expect("boolean skill field")
    }
    pub fn supplied(&self, key: &str) -> bool {
        self.config.is_some_and(|v| v.contains_key(key))
    }
}
