//! Single-character preset links. Read the donor's current gear once, then
//! expose ordinary, attributed buff entries to every downstream operation.
mod buffs;
mod preset;
mod sets;

use crate::{effects, equipment::Loadout, input::Input, panel::pieces, Failure, Result};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SupportRequest {
    character: String,
    target: Option<String>,
    stellar_mode: Option<String>,
    radiance: Option<bool>,
    buffs: Vec<Manual>,
    sources: Vec<Source>,
    artifact_effect_mode: String,
    artifact_config: Option<Map<String, Value>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    source_id: String,
    triggers: Value,
    // Decode independently: a damaged preset is a local issue, not a reason
    // to discard the other party members or to reserve this donor's gear.
    input: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manual {
    name: String,
    source_id: Option<String>,
    source_effect: Option<String>,
    source_character: Option<String>,
    source_buff: Option<String>,
}

impl Manual {
    fn replaces(&self, effect: &buffs::Effect<'_>) -> bool {
        if let Some(key) = self.source_effect.as_deref().filter(|s| !s.is_empty()) {
            return effect.source_effect.as_deref() == Some(key);
        }
        if let Some(id) = self.source_id.as_deref().filter(|s| !s.is_empty()) {
            return id == effect.source_id && self.name == effect.name;
        }
        // An unlinked legacy character buff names its donor. A generic
        // percentage or damage bonus cannot identify a specific weapon.
        self.name == effect.name && effect.name.starts_with(effect.source_character)
    }

    fn owner<'a>(&'a self, linked: &'a HashMap<&str, String>) -> Option<&'a str> {
        self.source_id
            .as_deref()
            .and_then(|id| linked.get(id))
            .map(String::as_str)
            .or(self.source_character.as_deref())
            .or_else(|| effects::owner(self.source_buff.as_deref().unwrap_or(&self.name)))
    }
}

impl SupportRequest {
    fn stellar(&self) -> bool {
        match self.stellar_mode.as_deref() {
            Some("stellar") => true,
            Some("ordinary") => false,
            _ => {
                matches!(
                    self.target.as_deref(),
                    Some("SandroneStellarSwirl" | "YumemizukiMizukiStellarSwirl")
                ) || self.character == "Vesna" && self.radiance == Some(true)
            }
        }
    }

    pub(crate) fn run(&self) -> Result<Value> {
        let mut linked = HashMap::new();
        let mut occupied = HashSet::new();
        let mut owners = HashSet::new();
        let mut reports = Vec::with_capacity(self.sources.len());
        let stellar = self.stellar();
        for (i, source) in self.sources.iter().enumerate() {
            let mut input: Input = match serde_json::from_value(source.input.clone()) {
                Ok(input) => input,
                Err(error) => {
                    let failure =
                        Failure::new("decode", format!("sources[{i}].input"), error.to_string());
                    reports.push(json!({"error":failure.to_string()}));
                    continue;
                }
            };
            if input.artifacts.iter().any(|a| occupied.contains(&a.id)) {
                reports.push(json!({"occupied":true}));
                continue;
            }
            preset::character(&mut input.character);
            let grant = match preset::weapon(&mut input.weapon) {
                Ok(grant) => grant,
                Err(error) => {
                    reports.push(json!({"error":error}));
                    continue;
                }
            };
            let panel = pieces(&input.artifacts).and_then(|gear| {
                Loadout::prepare(&input, false)?.equip(&gear.iter().collect::<Vec<_>>(), None)
            });
            let panel = match panel {
                Ok(panel) => panel,
                Err(error) => {
                    reports
                        .push(json!({"error":error.at(format!("sources[{i}].input")).to_string()}));
                    continue;
                }
            };
            let mut automatic =
                match buffs::generate(&source.source_id, &input, &panel, &source.triggers, stellar, grant)
                {
                    Ok(effects) => effects,
                    Err(error) => {
                        reports.push(json!({"error":error}));
                        continue;
                    }
                };
            occupied.extend(input.artifacts.iter().map(|a| a.id));
            let names: Vec<_> = automatic.iter().map(|e| e.name).collect();
            automatic.retain(|effect| !self.buffs.iter().any(|buff| buff.replaces(effect)));
            if !automatic.is_empty() {
                owners.insert(input.character.name.clone());
            }
            linked.insert(source.source_id.as_str(), input.character.name.clone());
            reports.push(json!({"effectNames":names,"automatic":automatic}));
        }

        let config = if self.artifact_effect_mode == "auto" {
            owners.extend(
                self.buffs
                    .iter()
                    .filter_map(|buff| buff.owner(&linked))
                    .map(str::to_owned),
            );
            sets::automatic(&self.character, &owners, self.artifact_config.as_ref())?
        } else {
            json!(self.artifact_config)
        };
        Ok(json!({"sources":reports,"effectiveArtifactConfig":config}))
    }
}
