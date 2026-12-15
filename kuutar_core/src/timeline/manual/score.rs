use super::{amplification, ManualAxis, ManualEffect, SpecialInput, SpecialScore};
use crate::reaction::resistance;
use crate::special::SpecialKind;
use crate::timeline::{Element, EventKind, Replay};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The caller supplies the expectation through all earlier damage stages.
/// This stage owns the ordinary amplification and the target resistance.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HitInput {
    pub event_id: String,
    pub target: usize,
    pub before_resistance: f64,
    pub resistance: f64,
    pub mastery: f64,
    pub bonus: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gate {
    pub action: String,
    pub part: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub gates: Vec<Gate>,
    pub hits: Vec<HitInput>,
    pub special_hits: Option<Vec<SpecialInput>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HitScore {
    pub event_id: String,
    pub target: usize,
    pub role: usize,
    pub amplification: f64,
    pub effective_resistance: f64,
    pub expectation: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Score {
    pub hits: Vec<HitScore>,
    pub special_hits: Vec<SpecialScore>,
    pub character_damage: [f64; 4],
    pub expectation: f64,
}

impl ManualAxis {
    /// Recompute which contacts actually occur. Reusing another build's
    /// reactions would leak both single-hit amplifiers and later resistance.
    pub fn replay_candidate(&self, gates: &[Gate]) -> Result<Replay, String> {
        if gates.is_empty() {
            return self.replay();
        }
        let mut axis = self.clone();
        let mut seen = HashSet::new();
        for gate in gates {
            let key = (&gate.action, &gate.part);
            let source = axis.actions.iter_mut().find(|a| (&a.id, &a.part) == key);
            let Some(action) = source.filter(|_| seen.insert(key)) else {
                return Err(format!(
                    "timeline.gates[{}/{}]: unknown or duplicate segment",
                    key.0, key.1
                ));
            };
            action.enabled = gate.enabled;
        }
        axis.replay()
    }

    pub fn score_batch(&self, candidates: &[Candidate]) -> Result<Vec<Score>, String> {
        candidates
            .iter()
            .enumerate()
            .map(|(i, candidate)| {
                self.replay_candidate(&candidate.gates)
                    .and_then(|trace| match &candidate.special_hits {
                        Some(derived) => trace.score_with_special(&candidate.hits, derived),
                        None => trace.score(&candidate.hits),
                    })
                    .map_err(|e| format!("timeline.candidates[{i}]: {e}"))
            })
            .collect()
    }
}

impl Replay {
    /// Inputs are keyed to actual event and enemy, including delayed hits.
    /// Missing or stale rows are errors even if the expected amount is zero.
    pub fn score(&self, hits: &[HitInput]) -> Result<Score, String> {
        self.score_with_special(hits, &[])
    }

    pub fn score_with_special(
        &self,
        hits: &[HitInput],
        derived: &[SpecialInput],
    ) -> Result<Score, String> {
        let mut rows = BTreeMap::new();
        for hit in hits {
            let key = (hit.event_id.as_str(), hit.target);
            if rows.insert(key, hit).is_some() {
                return Err(format!(
                    "timeline.score[{}:{}]: duplicate hit",
                    key.0, key.1
                ));
            }
            for (field, value) in [
                ("before_resistance", hit.before_resistance),
                ("resistance", hit.resistance),
                ("mastery", hit.mastery),
                ("bonus", hit.bonus),
            ] {
                if !value.is_finite() {
                    return Err(format!(
                        "timeline.score[{}:{}].{field}: non-finite number",
                        key.0, key.1
                    ));
                }
            }
        }
        let mut special = BTreeMap::new();
        for hit in derived {
            let key = (hit.event_id.as_str(), hit.target);
            if special.insert(key, hit).is_some() || rows.contains_key(&key) {
                return Err(format!(
                    "timeline.score[{}:{}]: duplicate hit",
                    key.0, key.1
                ));
            }
        }
        let mut amplifiers = HashMap::new();
        for event in &self.events {
            if let EventKind::Manual {
                reaction,
                effect: ManualEffect::Amplify,
            } = event.kind
            {
                let origin = event
                    .parent
                    .as_deref()
                    .expect("manual reaction belongs to a hit");
                amplifiers.insert((origin, event.targets[0]), reaction);
            }
        }
        let mut result = Score {
            hits: Vec::with_capacity(hits.len()),
            special_hits: Vec::with_capacity(derived.len()),
            character_damage: [0.0; 4],
            expectation: 0.0,
        };
        for event in &self.events {
            let Some(element) = event.hit_element() else {
                continue;
            };
            for status in &event.before {
                let key = (event.id.as_str(), status.target);
                let error = |reason: &str| format!("timeline.score[{}:{}]: {reason}", key.0, key.1);
                if let EventKind::Special(SpecialKind::Hit(impact)) = &event.kind {
                    let row = special
                        .remove(&key)
                        .ok_or_else(|| error("missing special hit"))?;
                    let scored = row.resolve(impact, event.at)?;
                    for share in &scored.contributions {
                        result
                            .add(share.role, share.damage.expectation)
                            .map_err(error)?;
                    }
                    result.special_hits.push(scored);
                    continue;
                }
                let row = rows.remove(&key).ok_or_else(|| error("missing hit"))?;
                let factor = match amplifiers.get(&key) {
                    Some(&reaction) => amplification(reaction, element, row.mastery, row.bonus)
                        .ok_or_else(|| error("invalid amplification"))?,
                    None => 1.0,
                };
                let reduced = row.resistance
                    - match element {
                        Element::Pyro | Element::Electro => status.pyro_electro_res_minus,
                        Element::Physical => status.physical_res_minus,
                        _ => 0.0,
                    };
                let amount = row.before_resistance * factor * resistance(reduced);
                result.add(event.role, amount).map_err(error)?;
                result.hits.push(HitScore {
                    event_id: event.id.clone(),
                    target: status.target,
                    role: event.role,
                    amplification: factor,
                    effective_resistance: reduced,
                    expectation: amount,
                });
            }
        }
        if let Some(&(id, target)) = rows.keys().chain(special.keys()).next() {
            return Err(format!("timeline.score[{id}:{target}]: hit did not occur"));
        }
        Ok(result)
    }
}

impl Score {
    fn add(&mut self, role: usize, amount: f64) -> Result<(), &'static str> {
        self.character_damage[role] += amount;
        self.expectation += amount;
        if !self.expectation.is_finite() || !self.character_damage[role].is_finite() {
            return Err("non-finite damage");
        }
        Ok(())
    }
}
