//! Native interpreter for the declarative character rules. Run once per
//! distinct segment state, before enumerating any artifact combinations.
use crate::{
    input::{Buff, Input},
    panel::{Panel, Stat},
    Failure, Result,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::{collections::HashMap, sync::OnceLock};

#[derive(Deserialize)]
struct Entry {
    fields: Vec<Field>,
    rule: Option<Rule>,
    owner: Option<String>,
}
#[derive(Deserialize)]
struct Field {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    default: Value,
    min: Option<f64>,
    max: Option<f64>,
    #[serde(rename = "optionCount")]
    count: Option<f64>,
}
#[derive(Deserialize)]
struct Rule {
    variables: Vec<(String, Value)>,
    when: Option<Value>,
    #[serde(default)]
    assertions: Vec<Assertion>,
    effects: Vec<Effect>,
}
#[derive(Deserialize)]
struct Effect {
    when: Option<Value>,
    attribute: Value,
    value: Value,
}
#[derive(Deserialize)]
struct Assertion {
    when: Value,
    message: String,
}

fn entry(name: &str) -> Option<&'static Entry> {
    static BOOK: OnceLock<HashMap<String, Entry>> = OnceLock::new();
    BOOK.get_or_init(|| {
        serde_json::from_str(include_str!("effects.json")).expect("bundled effect rule data")
    })
    .get(name)
}

pub(crate) fn known(name: &str) -> bool {
    entry(name).is_some()
}

pub(crate) fn owner(name: &str) -> Option<&'static str> {
    entry(name)?.owner.as_deref()
}

impl Field {
    fn accepts(&self, value: &Value) -> bool {
        let element = |x: &Value| {
            matches!(
                x.as_str(),
                Some(
                    "Pyro" | "Hydro" | "Electro" | "Cryo" | "Anemo" | "Geo" | "Physical" | "Dendro"
                )
            )
        };
        match self.kind.as_str() {
            "bool" => value.is_boolean(),
            "element4" => matches!(value.as_str(), Some("Pyro" | "Hydro" | "Electro" | "Cryo")),
            "element8" => element(value),
            "element8multi" => value.as_array().is_some_and(|a| a.iter().all(element)),
            "int" | "intInput" | "option" | "float" | "floatInput" | "floatPercentageInput" => {
                value.as_f64().is_some_and(|x| {
                    (self.kind.starts_with("float") || x.fract() == 0.)
                        && self.min.is_none_or(|min| x >= min)
                        && self.max.is_none_or(|max| x <= max)
                        && self.count.is_none_or(|count| x >= 0. && x < count)
                })
            }
            _ => false,
        }
    }
}

pub fn parameters(b: &Buff) -> Result<Value> {
    parameters_for(b, None)
}

fn parameters_for(b: &Buff, recipient: Option<crate::timeline::Element>) -> Result<Value> {
    let name = b.name.as_str();
    let data = entry(name).ok_or_else(|| Failure::unsupported("name", name))?;
    let mut args = if b.config == "NoConfig" || b.config.is_null() {
        Map::new()
    } else {
        b.config
            .as_object()
            .filter(|outer| outer.len() == 1)
            .and_then(|outer| outer.get(name))
            .and_then(Value::as_object)
            .cloned()
            .ok_or_else(|| Failure::unsupported(name, &b.config))?
    };
    if name == "AnastasyaHonors" {
        let legacy = args.remove("honors");
        if !args.contains_key("cryo_honors") && !args.contains_key("non_cryo_honors") {
            // Legacy buffs selected the bonus from the recipient, including explicit overrides.
            let cryo = args
                .get("recipient_element")
                .map_or(recipient == Some(crate::timeline::Element::Cryo), |v| {
                    v == "Cryo"
                });
            let shares = legacy.unwrap_or(json!(1));
            args.insert(
                "cryo_honors".into(),
                if cryo { shares.clone() } else { json!(0) },
            );
            args.insert(
                "non_cryo_honors".into(),
                if cryo { json!(0) } else { shares },
            );
        }
    }
    for (k, v) in &args {
        if data.fields.iter().any(|f| f.name == *k) {
            continue;
        }
        let accepted = match k.as_str() {
            // Both sets use the same selector, which omits mode in automatic mode.
            "mode" if name == "RealmMirrorNight" => entry("SpinMoonSerenade")
                .and_then(|effect| effect.fields.iter().find(|field| field.name == "mode"))
                .is_some_and(|field| field.accepts(v)),
            "active" | "recipient_is_magus" | "recipient_on_field" | "recipient_is_wielder" => {
                v.is_boolean()
            }
            "recipient_element" => {
                serde_json::from_value::<crate::timeline::Element>(v.clone()).is_ok()
            }
            "include_recipient_em" if name == "NahidaTalent1" => v.is_boolean(),
            "scope" if name == "IndependentDamageMultiplier" => v == 0 || v == "ordinary",
            // Linked presets carry the same five donor fields on every
            // Vodyanitsa effect. Use the original field schemas for the
            // fields that this particular effect does not consume.
            "hp" | "constellation" | "e_level" | "on_field" | "ordinary_mode"
                if name.starts_with("Vodyanitsa") =>
            {
                ["VodyanitsaE", "VodyanitsaA4", "VodyanitsaC1"]
                    .into_iter()
                    .filter_map(entry)
                    .flat_map(|effect| &effect.fields)
                    .find(|f| f.name == *k)
                    .is_some_and(|f| f.accepts(v))
            }
            _ => false,
        };
        if !accepted {
            return Err(Failure::unsupported(k, v));
        }
    }
    for field in &data.fields {
        let v = args
            .entry(field.name.as_str())
            .or_insert_with(|| field.default.clone());
        if !field.accepts(v) {
            return Err(Failure::unsupported(&field.name, &*v));
        }
    }
    Ok(Value::Object(args))
}

pub fn stat(key: &str) -> Result<Stat> {
    use Stat::*;
    Ok(match key {
        "CriticalBase" => CriticalRate,
        "CriticalDamageBase" => CriticalDamage,
        "BonusPyro" => PyroBonus,
        "BonusCryo" => CryoBonus,
        "BonusGeo" => GeoBonus,
        "BonusDendro" => DendroBonus,
        "BonusAnemo" => AnemoBonus,
        "BonusHydro" => HydroBonus,
        "BonusElectro" => ElectroBonus,
        "BonusPhysical" => PhysicalBonus,
        "EnhanceSwirlBase" => EnhanceSwirl,
        _ => serde_json::from_value(Value::String(key.into()))
            .map_err(|_| Failure::unsupported("attribute", key))?,
    })
}

fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn number(v: &Value) -> Result<f64> {
    v.as_f64().ok_or_else(|| {
        Failure::new(
            "effect",
            "number",
            format!("expected numeric value, found {v}"),
        )
    })
}

struct Context {
    root: Value,
    locals: Map<String, Value>,
}
impl Context {
    fn eval(&self, e: &Value) -> Result<Value> {
        if !e.is_object() {
            return Ok(e.clone());
        }
        if let Some(path) = e["ref"].as_str() {
            return Ok(path.split('.').fold(&self.root, |v, k| &v[k]).clone());
        }
        if let Some(name) = e["local"].as_str() {
            return self
                .locals
                .get(name)
                .cloned()
                .ok_or_else(|| Failure::unsupported("local", name));
        }
        let op = e["op"]
            .as_str()
            .ok_or_else(|| Failure::unsupported("operation", e))?;
        let args = e["args"]
            .as_array()
            .ok_or_else(|| Failure::unsupported("args", e))?;
        let at = |i: usize| self.eval(&args[i]);
        let num = |i| number(&at(i)?);
        let cond = |i| Ok::<_, Failure>(truth(&at(i)?));
        Ok(match op {
            "coalesce" => {
                for arg in args {
                    let v = self.eval(arg)?;
                    if !v.is_null() {
                        return Ok(v);
                    }
                }
                Value::Null
            }
            "if" => at(if cond(0)? { 1 } else { 2 })?,
            "and" | "or" => {
                let all = op == "and";
                for i in 0..args.len() {
                    if cond(i)? != all {
                        return Ok(Value::Bool(!all));
                    }
                }
                Value::Bool(all)
            }
            "not" => Value::Bool(!cond(0)?),
            "eq" => {
                let (a, b) = (at(0)?, at(1)?);
                Value::Bool(if a.is_number() && b.is_number() {
                    a.as_f64() == b.as_f64()
                } else {
                    a == b
                })
            }
            "lt" => Value::Bool(num(0)? < num(1)?),
            "gte" => Value::Bool(num(0)? >= num(1)?),
            "includes" => {
                let v = at(0)?;
                let item = at(1)?;
                Value::Bool(
                    v.as_array()
                        .ok_or_else(|| Failure::unsupported("includes", &v))?
                        .contains(&item),
                )
            }
            "at" => {
                let v = at(0)?;
                let n = num(1)?;
                if n < 0. || n.fract() != 0. {
                    return Err(Failure::unsupported("index", n));
                }
                v.get(n as usize)
                    .cloned()
                    .ok_or_else(|| Failure::unsupported("index", n))?
            }
            "sub" => json!(num(0)? - num(1)?),
            "div" => json!(crate::error::finite("effect", op, num(0)? / num(1)?)?),
            "floor" => json!(num(0)?.floor()),
            "min" | "max" | "add" | "mul" => {
                let mut v = num(0)?;
                for i in 1..args.len() {
                    let x = num(i)?;
                    v = match op {
                        "min" => v.min(x),
                        "max" => v.max(x),
                        "add" => v + x,
                        _ => v * x,
                    };
                }
                json!(crate::error::finite("effect", op, v)?)
            }
            _ => return Err(Failure::unsupported("op", op)),
        })
    }

    fn enabled(&self, when: &Option<Value>) -> Result<bool> {
        match when {
            Some(e) => Ok(truth(&self.eval(e)?)),
            None => Ok(true),
        }
    }
}

pub fn has_rule(name: &str) -> bool {
    entry(name).is_some_and(|e| e.rule.is_some())
}

pub fn apply(b: &Buff, input: &Input, p: &mut Panel) -> Result<()> {
    let name = b.name.as_str();
    let rule = entry(name)
        .and_then(|e| e.rule.as_ref())
        .ok_or_else(|| Failure::unsupported("name", name))?;
    let c = &input.character;
    let role = crate::catalog::character(&c.name, c.level, c.ascend)
        .ok_or_else(|| Failure::unsupported("character.name", &c.name))?;
    let params = parameters_for(b, Some(role.element))?;
    let element = params
        .get("recipient_element")
        .cloned()
        .unwrap_or_else(|| json!(role.element));
    let mut ctx = Context {
        root: json!({"parameters":params,"input":{
            "character":{"name":c.name,"constellation":c.constellation,"params":c.params},
            "team_effects":input.team_effects,"recipient_element":element,
            "recipient_on_field":c.params[&c.name]["on_field"]
        }}),
        locals: Map::new(),
    };
    for (key, expr) in &rule.variables {
        ctx.locals.insert(key.clone(), ctx.eval(expr)?);
    }
    if !ctx.enabled(&rule.when)? {
        return Ok(());
    }
    for assertion in &rule.assertions {
        if !truth(&ctx.eval(&assertion.when)?) {
            return Err(Failure::new("effect", "condition", &assertion.message));
        }
    }
    for effect in &rule.effects {
        if !ctx.enabled(&effect.when)? {
            continue;
        }
        let key = ctx.eval(&effect.attribute)?;
        let value = number(&ctx.eval(&effect.value)?)?;
        let stat = stat(
            key.as_str()
                .ok_or_else(|| Failure::unsupported("attribute", &key))?,
        )?;
        // Sucrose's percentage share contributes to damage, but not to
        // Nahida's dynamic maximum. Preserve fixed professional snapshots.
        let stat = if name == "SucroseTalent2" && stat == Stat::ElementalMastery
            && input.buffs.iter().any(|other| {
                other.name == "NahidaTalent1"
                    && other.config["NahidaTalent1"]["include_recipient_em"] == true
                    && crate::buffs::selected(other, &c.name)
            })
        {
            Stat::ElementalMasteryExtra
        } else {
            stat
        };
        let source = b.source.as_deref().unwrap_or(name);
        p.add(source, stat, value);
        match (name, stat) {
            (
                "OdetteMarvelousSplendor" | "OdetteC4SnowSwanDream" | "DionaC6StellarConduct",
                Stat::StellarSwirlBonus,
            ) => p.add(source, Stat::EnhanceStellarSuperconduct, value),
            ("OdetteC6MarvelousSplendor", Stat::StellarSwirlElevation) => {
                p.add(source, Stat::StellarConductElevation, value)
            }
            _ => (),
        }
    }
    Ok(())
}
