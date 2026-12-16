use super::*;
use crate::{
    dsl::Scratch,
    input::{Artifact, Slot},
    panel::Stat,
    search::{filters::Constraints, Objective},
};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Target {
    Skill {
        skill: Skill,
        reaction: String,
        infusion: Option<Element>,
    },
    Dsl {
        source: String,
    },
}

enum Scorer {
    Skill(Box<SkillScore>),
    Dsl(Objective, Scratch),
}
impl Scorer {
    fn evaluate(&mut self, gear: &[&Piece]) -> Result<(f64, Panel)> {
        match self {
            Self::Skill(bound) => bound.evaluate(gear),
            Self::Dsl(plan, scratch) => {
                let panel = plan.base().equip(gear, None)?;
                let score = plan.batch(gear, &panel, false, scratch)?;
                Ok((score, panel))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(super) struct Measurement {
    pub damage: f64,
    pub violation: f64,
}
impl Measurement {
    pub fn compare(&self, other: &Self) -> std::cmp::Ordering {
        if self.violation != other.violation {
            return self.violation.total_cmp(&other.violation);
        }
        let delta = self.damage - other.damage;
        let tolerance = 32. * f64::EPSILON * self.damage.abs().max(other.damage.abs());
        if delta.abs() <= tolerance {
            std::cmp::Ordering::Equal
        } else {
            other.damage.total_cmp(&self.damage)
        }
    }
}

#[derive(PartialEq, Eq, Hash)]
struct Equipment(Slot, crate::equipment::SetName, Vec<(Stat, u64)>);

type Key = Arc<[Equipment]>;
pub(super) struct Measurements<'a> {
    scorer: Scorer,
    constraints: &'a Constraints,
    control: &'a SearchControl<'a>,
    values: HashMap<Key, Measurement>,
    queue: VecDeque<Key>,
    pub evaluations: usize,
}
impl<'a> Measurements<'a> {
    pub fn new(
        input: &Input,
        target: &Target,
        constraints: &'a Constraints,
        control: &'a SearchControl<'a>,
    ) -> Result<Self> {
        let scorer = match target {
            Target::Skill {
                skill,
                reaction,
                infusion,
            } => Scorer::Skill(Box::new(SkillScore::bind(
                input, skill, reaction, *infusion,
            )?)),
            Target::Dsl { source } => Scorer::Dsl(
                Objective::compile(input, Some(source), None)?,
                Scratch::default(),
            ),
        };
        Ok(Self {
            scorer,
            constraints,
            control,
            values: HashMap::new(),
            queue: VecDeque::new(),
            evaluations: 0,
        })
    }

    fn evaluate(&mut self, pieces: &[Piece]) -> Result<(f64, Panel)> {
        self.scorer.evaluate(&pieces.iter().collect::<Vec<_>>())
    }

    pub fn panel(&mut self, items: &[Artifact]) -> Result<Value> {
        let gear = items.iter().map(Piece::new).collect::<Result<Vec<_>>>()?;
        Ok(totals(&self.evaluate(&gear)?.1))
    }

    pub fn measure(&mut self, items: &[Artifact]) -> Result<Measurement> {
        if self.control.cancelled.load(Ordering::Acquire) {
            return Err(Failure::new("cancelled", "dynamic_score", "cancelled"));
        }
        // One cache per request. All other conditions are fixed, and
        // inventory IDs do not enter the damage or panel calculation.
        let gear = items.iter().map(Piece::new).collect::<Result<Vec<_>>>()?;
        let key: Key = gear
            .iter()
            .map(|p| {
                Equipment(
                    p.slot,
                    p.set.clone(),
                    p.rolls.iter().map(|&(k, v)| (k, v.to_bits())).collect(),
                )
            })
            .collect();
        if let Some(value) = self.values.get(&key) {
            return Ok(*value);
        }
        let (damage, panel) = self.evaluate(&gear)?;
        let violation = self.constraints.score_violation(&panel);
        crate::error::finite("dynamic_score", "violation", violation)?;
        crate::error::finite("dynamic_score", "damage", damage)?;
        let value = Measurement { damage, violation };
        if self.queue.len() >= 12_000 {
            let old = self.queue.pop_front().expect("nonempty cache");
            self.values.remove(&old);
        }
        self.queue.push_back(key.clone());
        self.values.insert(key, value);
        self.evaluations += 1;
        Ok(value)
    }

    pub fn progress(&self, detail: Value) {
        (self.control.progress)(SearchProgress {
            candidate_space_known: Some(false),
            covered: self.evaluations,
            evaluated: self.evaluations,
            detail: Some(Box::new(detail)),
            ..Default::default()
        })
    }
}
