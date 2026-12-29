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

// Only successful sources may reserve gear, identify manual buffs or add a
// teammate for automatic set options. One failed source leaves all three intact.
#[derive(Default)]
struct Party<'a> {
    occupied: HashSet<u64>,
    linked: HashMap<&'a str, String>,
    owners: HashSet<String>,
}

impl<'a> Party<'a> {
    fn link(
        &mut self,
        i: usize,
        source: &'a Source,
        stellar: bool,
        manual: &[Manual],
        recipient: &str,
    ) -> std::result::Result<Value, String> {
        let path = format!("sources[{i}].input");
        let mut input: Input = serde_json::from_value(source.input.clone())
            .map_err(|e| Failure::new("decode", &path, e.to_string()).to_string())?;
        if input
            .artifacts
            .iter()
            .any(|a| self.occupied.contains(&a.id))
        {
            return Ok(json!({"occupied":true}));
        }

        preset::character(&mut input.character);
        let grant = preset::weapon(&mut input.weapon)?;
        let panel = pieces(&input.artifacts)
            .and_then(|gear| {
                Loadout::prepare(&input, false)?.equip(&gear.iter().collect::<Vec<_>>(), None)
            })
            .map_err(|e| e.at(path).to_string())?;
        let mut automatic = buffs::generate(
            &source.source_id,
            &input,
            &panel,
            &source.triggers,
            stellar,
            grant,
            sets::magus(recipient)
                && (sets::magus(&input.character.name)
                    || manual
                        .iter()
                        .filter_map(|b| b.owner(&self.linked))
                        .any(|name| name != recipient && sets::magus(name))),
        )?;

        // The source list shows all triggered effects, including manual overrides.
        let names: Vec<_> = automatic.iter().map(|e| e.name).collect();
        automatic.retain(|effect| !manual.iter().any(|buff| buff.replaces(effect)));
        self.occupied.extend(input.artifacts.iter().map(|a| a.id));
        if !automatic.is_empty() {
            self.owners.insert(input.character.name.clone());
        }
        self.linked
            .insert(&source.source_id, input.character.name.clone());
        Ok(json!({"effectNames":names,"automatic":automatic}))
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
        let mut party = Party::default();
        let stellar = self.stellar();
        let reports: Vec<_> = self
            .sources
            .iter()
            .enumerate()
            .map(|(i, source)| {
                party
                    .link(i, source, stellar, &self.buffs, &self.character)
                    .unwrap_or_else(|error| json!({"error":error}))
            })
            .collect();
        let config = if self.artifact_effect_mode == "auto" {
            party.owners.extend(
                self.buffs
                    .iter()
                    .filter_map(|buff| buff.owner(&party.linked))
                    .map(str::to_owned),
            );
            sets::automatic(
                &self.character,
                &party.owners,
                self.artifact_config.as_ref(),
            )?
        } else {
            json!(self.artifact_config)
        };
        Ok(json!({"sources":reports,"effectiveArtifactConfig":config}))
    }
}
