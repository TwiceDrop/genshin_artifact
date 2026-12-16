//! Optional hand-off after resolving contacts, health, snapshots and followers.
//! Numerical workers receive the operands for each path, never a previous
//! candidate's damage or a fixed list of reactions.
use crate::{
    joint::{batch::Evaluator, catalog::Catalog, probability, TeamIds},
    panel::Piece,
    search::filters::InventoryItem,
    special::Modifiers,
    team::Team,
    timeline::Position,
    Result,
};
use serde::Deserialize;

pub use crate::hit::Breakdown;
pub use crate::joint::batch::Summary;

/// Joint search owns the inventory, budget, progress and final CPU replay.
/// A numerical backend receives complete candidates in issue order.
pub trait JointScorer {
    fn max_batch(&self) -> usize;
    fn score_batch(&mut self, rows: Vec<Candidate>) -> Result<Vec<Summary>>;
}

/// Run a joint search after the caller extracts the operation discriminator.
/// Inventory constraints, budgets and independent top-row replay live in the
/// same scheduler used by the ordinary CPU entry point.
pub fn joint(
    value: serde_json::Value,
    control: &crate::SearchControl<'_>,
    backend: &mut dyn JointScorer,
) -> Result<serde_json::Value> {
    let request: crate::joint::JointRequest = serde_json::from_value(value)
        .map_err(|e| crate::Failure::new("decode", "request", e.to_string()))?;
    request.run_with_backend(control, backend)
}

#[derive(Debug, Clone, Copy)]
pub enum Factors {
    Ordinary(Breakdown),
    Special {
        base: f64,
        coefficient: f64,
        addend: f64,
        stats: Modifiers,
        resistance: f64,
    },
}

#[derive(Debug)]
pub struct Term {
    pub role: usize,
    pub weight: f64,
    pub factors: Factors,
}

/// One event per target. For a ranked event, each shot occupies one contiguous
/// row of 'members' terms in stable actor order. A direct hit has shots == 0.
#[derive(Debug)]
pub struct Event {
    pub at: Position,
    pub target: usize,
    pub offset: usize,
    pub members: usize,
    pub shots: usize,
}

#[derive(Default, Debug)]
pub struct Path {
    pub weight: f64,
    pub duration: f64,
    pub events: Vec<Event>,
    pub terms: Vec<Term>,
}

impl Path {
    pub(crate) fn hit(&mut self, at: Position, role: usize, target: usize, factors: Factors) {
        self.events.push(Event {
            at,
            target,
            offset: self.terms.len(),
            members: 1,
            shots: 0,
        });
        self.terms.push(Term {
            role,
            weight: 1.,
            factors,
        });
    }
}

#[derive(Debug)]
pub struct Candidate {
    pub ids: [[u64; 5]; 4],
    pub paths: Vec<Path>,
}

pub(crate) fn candidate(
    evaluator: &mut Evaluator<'_>,
    gear: &[Vec<Piece>; 4],
    ids: TeamIds,
    stop: impl Fn() -> bool,
) -> Result<Option<Candidate>> {
    let mut paths = Vec::new();
    let complete = probability::visit(
        |bits| evaluator.numbers(gear, bits),
        |(_, rolls)| rolls,
        |weight, (mut path, _)| {
            path.weight = weight;
            paths.push(path);
            Ok(())
        },
        stop,
    )?;
    Ok(complete.then_some(Candidate { ids, paths }))
}

/// Inputs intentionally match the team, inventory and candidates fields of
/// joint_batch. The optional backend owns its own control and output options.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    team: Team,
    inventory: Vec<InventoryItem>,
    candidates: Vec<TeamIds>,
}

impl Request {
    pub fn count(&self) -> usize {
        self.candidates.len()
    }

    /// Reuse the decision plan, evaluating all equipment-dependent conditions
    /// and probabilities for each row. Only complete candidates are emitted.
    pub fn visit(
        &self,
        mut emit: impl FnMut(Candidate) -> Result<()>,
        stop: impl Fn() -> bool,
    ) -> Result<bool> {
        let catalog = Catalog::new(&self.inventory)?;
        let mut evaluator = Evaluator::new(&self.team)?;
        for (index, ids) in self.candidates.iter().enumerate() {
            if stop() {
                return Ok(false);
            }
            let gear = catalog
                .select(ids)
                .map_err(|e| e.at(format!("candidates[{index}]")))?;
            let Some(row) = candidate(&mut evaluator, &gear, *ids, &stop)
                .map_err(|e| e.at(format!("candidates[{index}]")))?
            else {
                return Ok(false);
            };
            emit(row)?;
        }
        Ok(true)
    }
}
