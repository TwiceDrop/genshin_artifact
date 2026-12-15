use super::{ManualAxis, ManualReaction};
use crate::special::SpecialKind;
use crate::timeline::{Element, Event, EventKind, Position, Replay, Time};
use serde::Serialize;
use std::collections::HashMap;

/// Notify subscribers exactly once. Only Amplify changes the originating
/// damage. None of these events is itself a hit or an elemental application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ManualEffect {
    Notify,
    Amplify,
    Pickup(Element),
    Superconduct { until: Time },
    Chevreuse { source: usize, until: Time },
}

/// A diagnostic record, never a second reaction notification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Priority {
    pub hit: String,
    pub target: usize,
    pub selected: ManualReaction,
    pub automatic: String,
}

impl ManualAxis {
    pub fn replay(&self) -> Result<Replay, String> {
        let trace = match self.resources {
            Some(resources) => self
                .encounter
                .replay_with_resources(&self.actions, resources)?,
            None => self.encounter.replay(&self.actions)?,
        };
        self.apply_selections(trace, |_| true)
    }

    pub(crate) fn apply_selections(
        &self,
        mut trace: Replay,
        can_amplify: impl Fn(&Event) -> bool,
    ) -> Result<Replay, String> {
        let mut choices = HashMap::new();
        for s in &self.selections {
            self.check_selection(&s.action, &s.part, &s.reactions)?;
            let key = (s.action.as_str(), s.part.as_str());
            if choices.insert(key, &s.reactions).is_some() {
                return Err(format!(
                    "timeline.selections[{}/{}]: duplicate selection",
                    s.action, s.part
                ));
            }
        }
        let chevreuse = self.chevreuse_source()?;
        // Ordinary choices never spend gauges. Read only actual special facts
        // from this candidate; the mere presence of an enabler is insufficient.
        let mut automatic = HashMap::new();
        for e in &trace.events {
            let replaces = match e.kind {
                EventKind::Special(SpecialKind::StellarConduct) => ManualReaction::Superconduct,
                EventKind::Special(SpecialKind::StellarSwirl { .. }) => {
                    ManualReaction::Swirl(Element::Cryo)
                }
                EventKind::Special(SpecialKind::LunarCrystallize { .. }) => {
                    ManualReaction::Crystallize(Element::Hydro)
                }
                _ => continue,
            };
            if let Some(parent) = &e.parent {
                for &target in &e.targets {
                    automatic.insert((parent.as_str(), target, replaces), &e.id);
                }
            }
        }
        let mut manual = Vec::new();
        for hit in trace.events.iter().filter(|e| e.is_character_hit()) {
            let Some(&selected) = choices.get(&(hit.action.as_str(), hit.part.as_str())) else {
                continue;
            };
            for (i, &reaction) in selected.iter().enumerate() {
                // The automatic sequence runs through harmony at step 12.
                let at = Position {
                    step: hit.at.step + 13 + i as u32,
                    ..hit.at
                };
                for &target in &hit.targets {
                    if let Some(&retained) = automatic.get(&(hit.id.as_str(), target, reaction)) {
                        trace.priority.push(Priority {
                            hit: hit.id.clone(),
                            target,
                            selected: reaction,
                            automatic: retained.clone(),
                        });
                        continue;
                    }
                    let effect = match effect(reaction, at.time, chevreuse) {
                        ManualEffect::Amplify if !can_amplify(hit) => ManualEffect::Notify,
                        effect => effect,
                    };
                    manual.push(hit.child(
                        &format!("manual/{i}"),
                        at,
                        target,
                        EventKind::Manual { reaction, effect },
                    ));
                }
            }
        }
        trace.events.extend(manual);
        trace.events.sort_by(Event::chronological);
        resistance_windows(&mut trace);
        Ok(trace)
    }

    fn chevreuse_source(&self) -> Result<Option<usize>, String> {
        use Element::{Electro, Pyro};
        let Some(source) = self.chevreuse else {
            return Ok(None);
        };
        let actors = self.encounter.actors;
        if actors.get(source) != Some(&Pyro) {
            return Err("timeline.chevreuse: expected a Pyro owner slot".into());
        }
        Ok(
            (actors.contains(&Electro) && actors.iter().all(|e| matches!(e, Pyro | Electro)))
                .then_some(source),
        )
    }
}

fn effect(reaction: ManualReaction, time: Time, chevreuse: Option<usize>) -> ManualEffect {
    use ManualReaction::*;
    match (reaction, chevreuse) {
        (Vaporize | Melt, _) => ManualEffect::Amplify,
        (Superconduct, _) => ManualEffect::Superconduct {
            until: time + Time::ms(12000),
        },
        (Overload, Some(source)) => ManualEffect::Chevreuse {
            source,
            until: time + Time::ms(6000),
        },
        (Crystallize(element), _) => ManualEffect::Pickup(element),
        _ => ManualEffect::Notify,
    }
}

fn resistance_windows(trace: &mut Replay) {
    let mut physical = vec![Time::default(); trace.targets.len()];
    let mut pyro_electro = physical.clone();
    for event in &mut trace.events {
        if let EventKind::Manual { effect, .. } = event.kind {
            let target = event.targets[0];
            match effect {
                ManualEffect::Superconduct { until } => physical[target] = until,
                ManualEffect::Chevreuse { until, .. } => pyro_electro[target] = until,
                _ => {}
            }
        }
        for status in &mut event.before {
            if event.at.time < physical[status.target] {
                // The Polestar field and ordinary Superconduct do not stack.
                status.physical_res_minus = status.physical_res_minus.max(0.4);
            }
            if event.at.time < pyro_electro[status.target] {
                status.pyro_electro_res_minus = 0.4;
            }
        }
    }
}
