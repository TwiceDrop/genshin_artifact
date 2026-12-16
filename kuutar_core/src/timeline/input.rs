use super::{mona, BubbleTiming, Element, Position, Time};
use crate::special::Rules;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Inputs are expanded contacts from the character packages, with elemental
/// conversions already resolved. A switch is explicit even for an implicit
/// change of on-field character caused by a cast.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encounter {
    pub actors: [Element; 4],
    pub initial_active: usize,
    pub freezable: Vec<bool>,
    pub blizzard_strayer: [bool; 4],
    pub end: Time,
    pub end_hit: EndHit,
    pub special: Rules,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EndHit {
    Include,
    Exclude,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    /// Stable instance and segment keys survive time edits and sorting.
    pub id: String,
    pub part: String,
    pub at: Position,
    pub role: usize,
    pub targets: Vec<usize>,
    pub enabled: bool,
    pub kind: ActionKind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ActionKind {
    Switch,
    /// Talent uses the displayed 1–15 scale.
    MonaBurst {
        talent: u8,
        timing: BubbleTiming,
    },
    Hit {
        element: Element,
        application: Option<Application>,
        impulse: bool,
    },
    Apply {
        element: Element,
        application: Application,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Application {
    pub gauge: f64,
    pub icd: Option<Icd>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Icd {
    pub group: String,
    pub hits: u32,
    pub interval: Time,
}

impl Encounter {
    pub(super) fn validate(&self, actions: &[Action]) -> Result<(), String> {
        if self.initial_active >= self.actors.len() {
            return Err("timeline.initial_active: unknown party slot".into());
        }
        if self.freezable.is_empty() {
            return Err("timeline.freezable: missing targets".into());
        }
        // Leave room for timers and derived causal steps in the same clock.
        if self.end.ticks() > u64::MAX / 2 {
            return Err("timeline.end: time arithmetic would overflow".into());
        }
        let mut seen = HashSet::new();
        for (i, a) in actions.iter().enumerate() {
            let error = |msg: &str| format!("timeline.actions[{i}] ({}/{}).{msg}", a.id, a.part);
            if !seen.insert((&a.id, &a.part)) {
                return Err(error("part: duplicate segment in an action instance"));
            }
            if a.role >= self.actors.len() {
                return Err(error("role: unknown party slot"));
            }
            if a.at.root < 0 || a.at.root > i32::MAX - 20 || a.at.step > u32::MAX / 2 {
                return Err(error("at: invalid root or step for an input action"));
            }
            let mut targets = HashSet::new();
            for &target in &a.targets {
                if target >= self.freezable.len() || !targets.insert(target) {
                    return Err(error("targets: invalid or duplicate target"));
                }
            }
            if a.targets.is_empty() != matches!(a.kind, ActionKind::Switch) {
                return Err(error("targets: only a switch has no targets"));
            }
            match &a.kind {
                ActionKind::MonaBurst { talent, timing } => {
                    if self.actors[a.role] != Element::Hydro {
                        return Err(error("role: Mona burst requires a Hydro owner"));
                    }
                    if !(1..=15).contains(talent) {
                        return Err(error("talent: expected Mona burst level 1..=15"));
                    }
                    if timing.delay() > mona::LIMIT {
                        return Err(error("timing: bubble delay exceeds eight seconds"));
                    }
                }
                ActionKind::Hit {
                    element,
                    application: Some(app),
                    ..
                }
                | ActionKind::Apply {
                    element,
                    application: app,
                } => {
                    if *element == Element::Physical {
                        return Err(error("element: physical contacts cannot apply an element"));
                    }
                    if !app.gauge.is_finite() || app.gauge <= 0.0 {
                        return Err(error(
                            "application.gauge: expected a positive finite amount",
                        ));
                    }
                    if let Some(icd) = &app.icd {
                        if icd.group.is_empty()
                            || icd.hits == 0
                            || icd.interval.ticks() > u64::MAX / 2
                        {
                            return Err(error(
                                "application.icd: invalid group, hit count or interval",
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
