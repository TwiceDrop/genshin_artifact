//! Named targets are expanded once. The resulting score always uses the
//! same binding and arithmetic as an explicit MONA-DSL input.
use crate::{input::Input, Failure, Result};
use serde_json::Value;

pub fn source(input: &Input, goal: &Value) -> Result<String> {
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
        _ => Err(Failure::unsupported("goal.kind", &goal["kind"])),
    }
}
