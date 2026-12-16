//! Fold exact-probability paths into the event/state format consumed by both
//! editors. Identical states share their mass. Never average a gauge, health,
//! resource, or critical roll to construct a combat state that did not occur.
use super::{health, Hit, Panel, Plan, Report, Result};
use crate::panel::Stat::HP;
use crate::special::SpecialKind;
use crate::timeline::{EventKind, ManualEffect};
use serde_json::{json, Value};
use std::collections::HashMap;

impl Plan<'_> {
    /// Use actual automatic reactions from the same replay as the damage.
    /// When a manual selection lost priority its target stays attached to
    /// that automatic event for diagnostics. Do not emit another reaction.
    pub(super) fn effect_samples(&self, hits: &mut [Hit]) -> Vec<(String, Value)> {
        let replay = &self.compiled.replay;
        let events: HashMap<_, _> = replay.events.iter().map(|e| (e.id.as_str(), e)).collect();
        // Follow the editor's segment order, counting even the hits without
        // elemental applications or available manual reactions.
        let mut ordinals = HashMap::<&str, HashMap<&str, usize>>::new();
        for s in &self.compiled.segments {
            let parts = ordinals.entry(&s.action).or_default();
            let next = parts.len();
            parts.entry(&s.part).or_insert(next);
        }
        let mut reactions = HashMap::<(&str, usize), Vec<&str>>::new();
        let mut effects = Vec::new();
        for e in &replay.events {
            let mut value = match &e.kind {
                // Apply is the command. Application is its resolved outcome
                // per target and includes attempts blocked by the ICD.
                EventKind::Application {
                    element,
                    gauge,
                    accepted,
                    ..
                } => {
                    json!({"element":element,"gauge":gauge,"accepted":accepted})
                }
                EventKind::Frozen => json!({"label":"冻结"}),
                EventKind::Special(kind) => match kind {
                    SpecialKind::StellarConduct => json!({"label":"星超导"}),
                    SpecialKind::StellarSwirl { stacks, .. } => {
                        json!({"label":"星扩散","stacks":stacks})
                    }
                    SpecialKind::LunarCrystallize { count, .. } => {
                        json!({"label":"月结晶","stacks":count})
                    }
                    SpecialKind::Harmony { .. } => json!({"label":"月笼谐奏"}),
                    SpecialKind::VortexBurst { stacks } => {
                        json!({"label":"星涡爆发","stacks":stacks})
                    }
                    _ => continue,
                },
                EventKind::Manual { reaction, effect } => {
                    let expires = match effect {
                        ManualEffect::Superconduct { until }
                        | ManualEffect::Chevreuse { until, .. } => Some(until.seconds()),
                        _ => None,
                    };
                    json!({"reaction":reaction,"expires":expires})
                }
                _ => continue,
            };
            if matches!(e.kind, EventKind::Application { .. }) {
                value["kind"] = json!("application");
                value["phase"] = json!("application");
            } else {
                value["kind"] = json!("activate");
                value["phase"] = json!("reaction");
                value["trigger"] = json!(e.role);
                // Freeze belongs to the preceding application. Ordinary
                // and automatic reactions refer directly to their contact.
                if let Some(mut parent) = e.parent.as_deref().map(|id| events[id]) {
                    if matches!(parent.kind, EventKind::Application { .. }) {
                        parent = events[parent.parent.as_deref().unwrap()];
                    }
                    if parent.hit_element().is_some() {
                        for &target in &e.targets {
                            reactions
                                .entry((&parent.id, target))
                                .or_default()
                                .push(&e.id);
                        }
                    }
                }
            }
            let suppressed = replay
                .priority
                .iter()
                .filter(|item| item.automatic == e.id)
                .collect::<Vec<_>>();
            if !suppressed.is_empty() {
                value["priority"] = json!(suppressed);
            }
            value["time"] = json!(e.at.time.seconds());
            value["at"] = json!(e.at);
            value["eventId"] = json!(e.id);
            value["parentId"] = json!(e.parent);
            value["role"] = json!(e.role);
            value["active"] = json!(e.active);
            value["onField"] = json!(e.active == e.role);
            value["action"] = json!(e.action);
            value["segment"] = json!(e.part);
            if let Some(part) = ordinals
                .get(e.action.as_str())
                .and_then(|parts| parts.get(e.part.as_str()))
            {
                value["part"] = json!(part);
            }
            value["targets"] = json!(e.targets);
            value["source"] = json!(e.kind);
            effects.push((e.id.clone(), value));
        }
        for hit in hits {
            if hit.category == "equipment" {
                continue;
            }
            let e = events[hit.event_id.as_str()];
            let mut links = serde_json::Map::new();
            if let EventKind::Special(SpecialKind::Hit(_)) = e.kind {
                // The impact can have several damage contributors. Its
                // trigger is the owner of the replay event, never the
                // contributor selected for this damage row.
                let mut cause = events[e.parent.as_deref().unwrap()];
                if matches!(cause.kind, EventKind::Special(SpecialKind::Launch { .. })) {
                    cause = events[cause.parent.as_deref().unwrap()];
                }
                links.insert("trigger".into(), json!(e.role));
                links.insert("reactionId".into(), json!(cause.id));
                links.insert("parentId".into(), json!(e.parent));
            }
            if let Some(ids) = reactions.get(&(e.id.as_str(), hit.target)) {
                links.insert("trigger".into(), json!(e.role));
                links.insert("reactions".into(), json!(ids));
            }
            if !links.is_empty() {
                hit.analysis["eventTrace"] = Value::Object(links);
            }
        }
        effects
    }

    pub(super) fn health_samples(
        &self,
        base: &[Panel; 4],
        history: &health::History,
    ) -> Result<Vec<Value>> {
        history.snapshots.iter().map(|&(at,state)| {
            let panels=self.panels(base,at,state)?;
            let max=panels.each_ref().map(|p|p[HP]);
            let hp:[f64;4]=std::array::from_fn(|r|max[r]*state.ratios[r]);
            Ok(json!({"time":at.time.seconds(),"at":at,"ratios":state.ratios,"hp":hp,"maxHP":max,"fanfare":state.fanfare,"overflow":state.overflow,"label":"生命"}))
        }).collect()
    }
}

struct Bucket {
    id: String,
    channel: &'static str,
    probability: f64,
    states: Vec<(Value, f64)>,
    by_value: HashMap<String, usize>,
}

#[derive(Default)]
pub(crate) struct Trace {
    events: Vec<Bucket>,
    by_id: HashMap<String, usize>,
}

impl Trace {
    fn push(&mut self, channel: &'static str, key: String, weight: f64, value: Value) {
        let id = format!("{channel}/{key}");
        let index = *self.by_id.entry(id.clone()).or_insert_with(|| {
            let i = self.events.len();
            self.events.push(Bucket {
                id,
                channel,
                probability: 0.,
                states: Vec::new(),
                by_value: HashMap::new(),
            });
            i
        });
        let row = &mut self.events[index];
        row.probability += weight;
        let state = *row.by_value.entry(value.to_string()).or_insert_with(|| {
            let i = row.states.len();
            row.states.push((value, 0.));
            i
        });
        row.states[state].1 += weight;
    }
    pub(crate) fn record(&mut self, weight: f64, report: Report) {
        let mut parts = HashMap::<(String, bool), HashMap<String, usize>>::new();
        for mut h in report.hits {
            // Automatic follow-up hits never occupy a slot of the original
            // character action in the reaction editor.
            let character = h.index.is_some();
            let order = parts.entry((h.action.clone(), character)).or_default();
            let next = order.len();
            let key = if character { &h.part } else { &h.event_id };
            let part = *order.entry(key.clone()).or_insert(next);
            let mut value = json!({
                "eventId":h.event_id,"time":h.at.time.seconds(),"at":h.at,"role":h.role,"active":h.active,
                "onField":h.active==h.role,"action":h.action,"segment":h.part,"target":h.target,
                "part":part,"index":h.index,"damageModel":h.model,"category":h.category,
                "label":h.analysis["skill"],"element":h.element,"snapshot":h.snapshot,
                "fanfare":h.health.fanfare,"furina_overflow":h.health.overflow,"hp_ratios":h.health.ratios,
                "hp":h.analysis["panel"]["hp"],"atk":h.analysis["panel"]["atk"],
                "non_critical":h.damage.non_critical,"critical":h.damage.critical,"expectation":h.damage.expectation,
            });
            let chance = h.analysis["event_probability"].as_f64().unwrap_or(1.);
            if let Some(Value::Object(links)) =
                h.analysis.as_object_mut().unwrap().remove("eventTrace")
            {
                value.as_object_mut().unwrap().extend(links);
            }
            value["phase"] = json!(if value.get("reactionId").is_some() {
                "reaction_damage"
            } else {
                "hit"
            });
            value["native"] = h.analysis;
            self.push(
                "hits",
                format!("{}/{}/{}", h.event_id, h.role, h.target),
                weight * chance,
                value,
            );
        }
        let mut occurrence = HashMap::new();
        let mut key = |channel: &str, time: u64, role: usize, label: &str| {
            let name = format!("{channel}/{time}/{role}/{label}");
            let n = occurrence.entry(name.clone()).or_insert(0);
            *n += 1;
            format!("{name}/{n}")
        };
        for value in report.samples {
            let id = key("hp", value["at"]["time"].as_u64().unwrap(), 0, "");
            self.push("health", id, weight, value);
        }
        for h in report.heals {
            let id = key("heal", h.at.time.ticks(), h.role, &h.healing);
            let mut value = json!(h);
            value["label"] = json!(h.healing);
            value["amount"] = json!(h.applied);
            value["time"] = json!(h.at.time.seconds());
            self.push("heals", id, weight, value);
        }
        for r in report.resources {
            let id = key("resource", r.at.time.ticks(), r.role, &r.resource);
            let mut value = json!(r);
            value["amount"] = json!(r.after - r.before);
            value["time"] = json!(r.at.time.seconds());
            self.push("resources", id, weight, value);
        }
        for r in report.energy {
            let id = key("energy", r.at.time.ticks(), r.role, &r.reason);
            let mut value = json!(r);
            value["resource"] = json!("元素能量");
            value["label"] = json!(r.reason);
            value["time"] = json!(r.at.time.seconds());
            self.push("resources", id, weight, value);
        }
        for (id, value) in report.effects {
            let channel = if value["kind"] == "application" {
                "applications"
            } else {
                "effects"
            };
            self.push(channel, id, weight, value);
        }
    }
    pub(crate) fn finish(self) -> Value {
        let events=self.events.into_iter().map(|row|{
            let states=row.states.into_iter().enumerate().map(|(state,(value,probability))|{
                json!({"state":state,"probability":probability,"value":value})
            }).collect::<Vec<_>>();
            json!({"id":row.id,"channel":row.channel,"probability":row.probability,"states":states})
        }).collect::<Vec<_>>();
        json!({"events":events})
    }
}
