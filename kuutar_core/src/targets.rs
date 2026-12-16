//! Named targets are expanded once. The resulting score always uses the
//! same binding and arithmetic as an explicit MONA-DSL input.
mod common;
mod recipes;
use crate::{input::Input, Failure, Result};
pub(crate) use common::Common;
use serde_json::{json, Value};

pub fn source(input: &Input, goal: &Value) -> Result<String> {
    if goal["use_dsl"] == true {
        return goal["dsl_source"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| Failure::unsupported("goal.dsl_source", &goal["dsl_source"]));
    }
    match goal["kind"].as_str() {
        Some("skill") => {
            let name = goal["skill"]
                .as_str()
                .ok_or_else(|| Failure::unsupported("goal.skill", &goal["skill"]))?;
            let branch = goal["branch"]
                .as_str()
                .ok_or_else(|| Failure::unsupported("goal.branch", &goal["branch"]))?;
            let component = goal["component"]
                .as_str()
                .ok_or_else(|| Failure::unsupported("goal.component", &goal["component"]))?;
            for key in [name, branch, component] {
                if key.is_empty()
                    || !key
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                {
                    return Err(Failure::unsupported("goal", key));
                }
            }
            let args = match goal.get("config") {
                None => String::new(),
                Some(Value::Object(opts)) => format!("({})", Value::Object(opts.clone())),
                Some(v) => return Err(Failure::unsupported("goal.config", v)),
            };
            Ok(format!(
                "dmg hit = {}.{name}{args}\nresult = hit.{branch}.{component}",
                input.character.name
            ))
        }
        Some("default") | None => recipes::source(input, goal),
        _ => Err(Failure::unsupported("goal.kind", &goal["kind"])),
    }
}

/// Read the same externally tagged target configuration as saved presets.
/// Metadata contains field types and owners only, no implicit scoring inputs.
pub(crate) fn options<'a>(input: &Input, goal: &'a Value) -> Result<(&'a str, &'a Value)> {
    use std::sync::OnceLock;
    static CATALOG: OnceLock<Value> = OnceLock::new();
    let table = CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("targets/catalog.json")).expect("target metadata")
    });
    let name = goal["name"]
        .as_str()
        .ok_or_else(|| Failure::unsupported("goal.name", &goal["name"]))?;
    let def = &table[name];
    if def["owner"] != "common" && def["owner"] != input.character.name {
        return Err(Failure::unsupported(
            "goal.name",
            format!("{name} for {}", input.character.name),
        ));
    }
    let fields = def["fields"].as_object().expect("target fields");
    if fields.is_empty() && goal["params"] == "NoConfig" {
        return Ok((name, &Value::Null));
    }
    let p = &goal["params"][name];
    let obj = p
        .as_object()
        .ok_or_else(|| Failure::unsupported("goal.params", &goal["params"]))?;
    if obj.len() != fields.len() {
        return Err(Failure::unsupported(format!("goal.params.{name}"), p));
    }
    for (key, kind) in fields {
        let x = &p[key];
        let valid = match kind.as_str() {
            Some("bool") => x.is_boolean(),
            Some("int") => x.as_f64().is_some_and(|v| v.fract() == 0.),
            Some("float") => x.is_number(),
            _ => x
                .as_u64()
                .zip(kind.as_u64())
                .is_some_and(|(n, len)| n < len),
        };
        if !valid {
            return Err(Failure::unsupported(format!("goal.params.{name}.{key}"), x));
        }
    }
    Ok((name, p))
}
