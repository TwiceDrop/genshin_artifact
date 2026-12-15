use super::Rotation;
use crate::special::{LinneaConfig, MityaConfig, Rules, SpecialResources};
use crate::timeline::{Element, EndHit, Position, Time};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub element: Element,
    pub moonsign: bool,
    pub lunar: bool,
    pub conduct: bool,
    pub swirl: bool,
    pub replaces: bool,
    pub actions: BTreeMap<String, ActionRule>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ActionRule {
    pub offset: Time,
    pub frames: Option<u64>,
    pub parameters: BTreeMap<String, Parameter>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub min: f64,
    pub max: f64,
    pub integer: bool,
}

pub fn catalog() -> &'static BTreeMap<String, Package> {
    static RULES: OnceLock<BTreeMap<String, Package>> = OnceLock::new();
    RULES.get_or_init(|| {
        serde_json::from_str(include_str!("actions.json")).expect("compiled action declarations")
    })
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Axis {
    pub format: String,
    pub format_version: usize,
    pub rules_version: Option<String>,
    pub id: String,
    pub title: String,
    pub end_hit: EndHit,
    pub initial_active_slot: String,
    pub members: [Member; 4],
    pub timeline: Vec<Command>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub slot: String,
    pub character: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CommandKind {
    Action,
    Switch,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Command {
    pub id: String,
    pub kind: CommandKind,
    pub actor: String,
    pub action: Option<String>,
    pub time_ms: f64,
    pub params: Option<BTreeMap<String, f64>>,
    pub when: Option<Condition>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Condition {
    pub slot: Option<String>,
    pub constellation_at_least: u8,
    pub otherwise_time_ms: Option<f64>,
}

#[derive(Clone, Debug)]
pub(super) struct Root<'a> {
    pub command: &'a Command,
    pub role: usize,
    pub at: Position,
    pub offset: Time,
}

impl Root<'_> {
    pub fn id(&self) -> &str {
        &self.command.id
    }
    pub fn name(&self) -> &str {
        self.command.action.as_deref().unwrap_or("switch")
    }
    pub fn is_cast(&self, which: &str) -> bool {
        self.name().split('.').next() == Some(which)
    }
}

impl Command {
    pub fn param(&self, key: &str) -> Option<f64> {
        self.params.as_ref()?.get(key).copied()
    }

    fn validate(&self, name: &str, package: &Package) -> Result<Time, String> {
        let entry = match (self.kind, self.action.as_deref()) {
            (CommandKind::Switch, None) if self.params.as_ref().is_none_or(BTreeMap::is_empty) => {
                return Ok(Time::ms(0))
            }
            (CommandKind::Action, Some(id)) => package
                .actions
                .get(id)
                .ok_or_else(|| format!("rotation.{}: unknown action {name}/{id}", self.id))?,
            _ => {
                return Err(format!(
                    "rotation.{}: command type and action disagree",
                    self.id
                ))
            }
        };
        if let Some(params) = &self.params {
            for (key, &value) in params {
                let error = || {
                    format!(
                        "rotation.{}.params.{key}: unsupported parameter or value {value}",
                        self.id
                    )
                };
                let bound = entry.parameters.get(key).ok_or_else(error)?;
                if !value.is_finite()
                    || value < bound.min
                    || value > bound.max
                    || (bound.integer && value.fract() != 0.0)
                {
                    return Err(error());
                }
                if key.ends_with("Ms") {
                    clock(value)?;
                }
            }
        }
        match (name, self.action.as_deref()) {
            ("Mona", Some("burst")) => {
                Ok(Time::frames(108) + clock(self.param("bubbleDelayMs").unwrap_or(8000.0))?)
            }
            ("Mitya", Some("charged")) => clock(self.param("holdMs").unwrap_or(2800.0)),
            ("Faruzan", Some("charged")) => {
                Ok(Time::frames(119) + clock(self.param("travelMs").unwrap_or(0.0))?)
            }
            _ => Ok(entry.offset),
        }
    }
}

/// Accept the floating point residue of the editor's millisecond values.
pub(super) fn clock(ms: f64) -> Result<Time, String> {
    let ticks = ms * 3.0;
    if !ticks.is_finite()
        || ticks < 0.0
        || ticks > (u64::MAX / 4) as f64
        || (ticks - ticks.round()).abs() > 3e-6
    {
        return Err(format!(
            "rotation.timeMs: {ms} is outside the supported clock"
        ));
    }
    Ok(Time::from_ticks(ticks.round() as u64))
}

impl Axis {
    pub(super) fn slot(&self, name: &str) -> Result<usize, String> {
        self.members
            .iter()
            .position(|m| m.slot == name)
            .ok_or_else(|| format!("rotation.members: unknown slot {name}"))
    }
}

impl Rotation {
    pub(super) fn roots(&self) -> Result<Vec<Root<'_>>, String> {
        let axis = &self.axis;
        if axis.format != "mona-action-axis"
            || axis.format_version != 1
            || axis.id.is_empty()
            || axis.title.is_empty()
        {
            return Err("rotation.axis: invalid action axis identity or version".into());
        }
        let mut slots = HashSet::new();
        let mut names = HashSet::new();
        for (i, m) in axis.members.iter().enumerate() {
            let c = &self.characters[i];
            if c.name != m.character
                || !catalog().contains_key(&m.character)
                || !slots.insert(&m.slot)
                || !names.insert(&m.character)
            {
                return Err(format!(
                    "rotation.members[{i}]: invalid or duplicate profile {}/{}",
                    m.slot, m.character
                ));
            }
            if !(1..=100).contains(&c.level)
                || c.constellation > 6
                || [c.skill1, c.skill2, c.skill3].into_iter().any(|v| v > 14)
            {
                return Err(format!(
                    "rotation.characters[{i}]: level, constellation or talent index out of range"
                ));
            }
        }
        let mut seen = HashSet::new();
        let mut roots = Vec::new();
        for (i, command) in axis.timeline.iter().enumerate() {
            if !seen.insert(&command.id) {
                return Err(format!(
                    "rotation.timeline[{i}]: duplicate id {}",
                    command.id
                ));
            }
            let role = axis.slot(&command.actor)?;
            let name = &self.characters[role].name;
            let offset = command.validate(name, &catalog()[name])?;
            let mut time = clock(command.time_ms)?;
            if let Some(when) = &command.when {
                let conditional = axis.slot(when.slot.as_deref().unwrap_or(&command.actor))?;
                if when.constellation_at_least > 6 {
                    return Err(format!(
                        "rotation.timeline[{i}].when: invalid constellation"
                    ));
                }
                let otherwise = when.otherwise_time_ms.map(clock).transpose()?;
                if self.characters[conditional].constellation < when.constellation_at_least {
                    let Some(t) = otherwise else { continue };
                    time = t;
                }
            }
            let order = i32::try_from(i)
                .ok()
                .filter(|i| *i < i32::MAX / 100 - 2)
                .ok_or_else(|| format!("rotation.timeline[{i}]: root order overflow"))?;
            // The JS source uses root - 0.5 for implicit switches. Reserving
            // the preceding integer keeps them strictly between commands.
            let at = Position {
                time,
                root: order * 100,
                order,
                step: 0,
            };
            roots.push(Root {
                command,
                role,
                at,
                offset,
            });
        }
        roots.sort_by_key(|r| r.at);
        Ok(roots)
    }

    pub(super) fn rules(&self) -> ([Element; 4], Rules, SpecialResources) {
        let party = self.characters.each_ref().map(|c| &catalog()[&c.name]);
        let elements = party.map(|c| c.element);
        let special = Rules {
            lunar: party.iter().any(|p| p.lunar),
            conduct: party.iter().any(|p| p.conduct),
            swirl: party.iter().any(|p| p.swirl) && elements.contains(&Element::Anemo),
            enhanced: self
                .characters
                .iter()
                .any(|c| c.name == "Anastasya" && c.talent2()),
            replace_prism: party.iter().any(|p| p.replaces),
        };
        let resources = SpecialResources {
            linnea: self
                .characters
                .iter()
                .enumerate()
                .find(|(_, c)| c.name == "Linnea" && c.constellation >= 1)
                .map(|(role, c)| LinneaConfig {
                    role,
                    constellation: c.constellation,
                }),
            mitya: self
                .characters
                .iter()
                .enumerate()
                .find(|(_, c)| c.name == "Mitya")
                .map(|(role, c)| MityaConfig {
                    role,
                    constellation: c.constellation,
                    talent1: c.talent1(),
                    talent4: c.talent2(),
                }),
        };
        (elements, special, resources)
    }
}
