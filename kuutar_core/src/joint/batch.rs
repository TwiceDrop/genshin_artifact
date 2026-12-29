//! The search, explicit candidate batches and independent numeric backends
//! consume the same temporally resolved reports.
use super::{catalog::Catalog, probability, TeamIds};
use crate::{
    error::finite,
    panel::{Panel, Piece},
    search::filters::InventoryItem,
    team::{self, Plan, PlanMode, Report, Team},
    Failure, Result, SearchControl, SearchProgress,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Summary {
    pub damage: f64,
    pub dps: f64,
    pub duration: f64,
    pub contributions: [f64; 4],
    pub critical: [f64; 4],
    pub non_critical: [f64; 4],
    pub branches: usize,
    pub probability_mass: f64,
}

impl Summary {
    fn add(&mut self, weight: f64, report: &Report) {
        self.branches += 1;
        self.probability_mass += weight;
        self.duration += weight * report.duration;
        for i in 0..4 {
            self.contributions[i] += weight * report.contributions[i];
            self.critical[i] += weight * report.critical[i];
            self.non_critical[i] += weight * report.non_critical[i];
        }
    }

    fn finish(mut self) -> Result<Self> {
        self.damage = finite("joint", "damage", self.contributions.iter().sum())?;
        self.dps = finite("joint", "dps", self.damage / self.duration)?;
        finite("joint", "critical", self.critical.iter().sum())?;
        finite("joint", "non_critical", self.non_critical.iter().sum())?;
        Ok(self)
    }
}

#[derive(Serialize)]
pub(crate) struct WeightedReport {
    pub weight: f64,
    pub report: Report,
}

fn integrate(
    evaluate: impl FnMut(&[bool]) -> Result<Report>,
    detail: bool,
    stop: impl Fn() -> bool,
) -> Result<Option<(Summary, Vec<WeightedReport>)>> {
    let mut result = Summary::default();
    let mut paths = Vec::new();
    let complete = probability::visit(
        evaluate,
        |report| &report.rolls,
        |weight, report| {
            result.add(weight, &report);
            if detail {
                paths.push(WeightedReport { weight, report });
            }
            Ok(())
        },
        stop,
    )?;
    if complete {
        Ok(Some((result.finish()?, paths)))
    } else {
        Ok(None)
    }
}

/// Plans contain the rotation and bound skills only. Every score reads a
/// fresh candidate panel, probability history and event eligibility.
pub(crate) struct Evaluator<'a> {
    team: &'a Team,
    plans: Vec<(Vec<bool>, Plan<'a>)>,
}

impl<'a> Evaluator<'a> {
    pub fn new(team: &'a Team) -> Result<Self> {
        Self::with_mode(team, PlanMode::Score)
    }

    fn with_mode(team: &'a Team, mode: PlanMode) -> Result<Self> {
        let plans = vec![(Vec::new(), Plan::prepare(team, &[], mode)?)];
        Ok(Self { team, plans })
    }

    fn plan(&mut self, path: &[bool]) -> Result<&Plan<'a>> {
        // A failed refund is the rotation's ordinary preview. Rebind up
        // to the next successful refund, which can unlock more pulses.
        // Healing rolls follow these decisions and affect numeric history
        // only. Keep them out of the rotation cache.
        let (mut depth, mut end) = (0, 0);
        loop {
            let n = self.plans[depth].1.rotation_rolls().min(path.len());
            if n <= end {
                break;
            }
            let Some(next) = path[end..n].iter().position(|&bit| bit) else {
                break;
            };
            end += next + 1;
            let key = &path[..end];
            depth += 1;
            if self
                .plans
                .get(depth)
                .is_none_or(|(previous, _)| previous != key)
            {
                // Keep the ancestors of the current DFS branch only. The
                // number of resident plans grows with pulse depth, never
                // with the number of possible outcome combinations.
                self.plans.truncate(depth);
                let plan = Plan::prepare(self.team, key, self.plans[0].1.mode)?;
                self.plans.push((key.to_vec(), plan));
            }
        }
        Ok(&self.plans[depth].1)
    }

    pub fn panels(&mut self, gear: &[Vec<Piece>; 4]) -> Result<[Panel; 4]> {
        self.plan(&[])?.constraint_panels(gear)
    }

    #[cfg(feature = "numeric")]
    pub(crate) fn numbers(
        &mut self,
        gear: &[Vec<Piece>; 4],
        bits: &[bool],
    ) -> Result<(crate::numeric::Path, Vec<crate::rotation::Roll>)> {
        self.plan(bits)?.numbers(gear, bits)
    }

    pub(crate) fn score(
        &mut self,
        gear: &[Vec<Piece>; 4],
        detail: bool,
        stop: impl Fn() -> bool,
    ) -> Result<Option<(Summary, Vec<WeightedReport>)>> {
        integrate(
            |path| self.plan(path)?.score_with_decisions(gear, detail, path),
            detail,
            stop,
        )
    }
}

/// Re-bind through the independent single-team entry, including the
/// original artifacts. No cached rotation plan is reused here.
pub(crate) fn reference(
    team: &Team,
    detail: bool,
    stop: impl Fn() -> bool,
) -> Result<Option<(Summary, Vec<WeightedReport>)>> {
    integrate(|path| team::evaluate(team, path), detail, stop)
}

/// Commit each path to the display trace before scoring the next one. A
/// five-slot inventory is unnecessary when evaluating an existing loadout.
pub(crate) fn integrated_trace(team: &Team, control: &SearchControl<'_>) -> Result<Value> {
    let mut evaluator = Evaluator::with_mode(team, PlanMode::View)?;
    let mut gear = std::array::from_fn(|_| Vec::new());
    for (i, profile) in team.profiles.iter().enumerate() {
        gear[i] = crate::panel::pieces(&profile.artifacts)
            .map_err(|e| e.at(format!("team.profiles[{i}]")))?;
    }
    let panels = evaluator.panels(&gear)?;
    let panels: Vec<_> = panels
        .iter()
        .enumerate()
        .map(|(i, p)| p.describe_stats(&team.profiles[i].character.name))
        .collect();
    let mut summary = Summary::default();
    let mut trace = team::trace::Trace::default();
    let complete = probability::visit(
        |bits| evaluator.plan(bits)?.score_with_decisions(&gear, true, bits),
        |r| &r.rolls,
        |weight, report| {
            summary.add(weight, &report);
            trace.record(weight, report);
            Ok(())
        },
        || control.cancelled.load(Ordering::Relaxed),
    )?;
    if !complete {
        return Ok(json!({"cancelled":true}));
    }
    let mut response = json!({"summary":summary.finish()?,"panels":panels,"cancelled":false});
    response["eventTrace"] = trace.finish();
    Ok(response)
}

pub(super) fn compare(batch: &Summary, direct: &Summary, ids: &TeamIds) -> Result<()> {
    // Independent scoring and replay can round the same sum differently.
    // Scale with the value so small probabilities retain the same precision.
    fn matches(a: f64, b: f64) -> bool {
        a.is_finite() && b.is_finite() && (a - b).abs() <= 8.0 * f64::EPSILON * a.abs().max(b.abs())
    }

    let consistent = batch.branches == direct.branches
        && matches(batch.damage, direct.damage)
        && matches(batch.dps, direct.dps)
        && matches(batch.duration, direct.duration)
        && matches(batch.probability_mass, direct.probability_mass)
        && (0..4).all(|i| {
            matches(batch.contributions[i], direct.contributions[i])
                && matches(batch.critical[i], direct.critical[i])
                && matches(batch.non_critical[i], direct.non_critical[i])
        });
    if !consistent {
        return Err(Failure::new(
            "compare",
            format!("candidate{ids:?}"),
            format!("batch {batch:?} differs from detail {direct:?}"),
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BatchRequest {
    team: Team,
    inventory: Vec<InventoryItem>,
    candidates: Vec<TeamIds>,
    #[serde(default)]
    detail: bool,
    #[serde(default)]
    verify: bool,
}

impl BatchRequest {
    pub(crate) fn run(&self, control: &SearchControl<'_>) -> Result<Value> {
        let started = Instant::now();
        let catalog = Catalog::new(&self.inventory)?;
        let mut evaluator = Evaluator::new(&self.team)?;
        let prepared = started.elapsed();
        let mut elapsed = Duration::ZERO;
        let mut progress = SearchProgress {
            candidates: self.candidates.len(),
            ..SearchProgress::default()
        };
        (control.progress)(progress.clone());
        let stop = || control.cancelled.load(Ordering::Acquire);
        let mut rows = Vec::new();
        for (index, ids) in self.candidates.iter().enumerate() {
            if stop() {
                break;
            }
            let start = Instant::now();
            let field = |e: Failure| e.at(format!("candidates[{index}]"));
            let gear = catalog.select(ids).map_err(field)?;
            let Some((summary, paths)) =
                evaluator.score(&gear, self.detail, stop).map_err(field)?
            else {
                break;
            };
            elapsed += start.elapsed();
            if self.verify {
                let Some((direct, events)) =
                    reference(&catalog.team(&self.team, ids), self.detail, stop).map_err(field)?
                else {
                    break;
                };
                compare(&summary, &direct, ids)?;
                if self.detail && json!(paths) != json!(events) {
                    return Err(Failure::new(
                        "compare",
                        format!("candidates[{index}].paths"),
                        "event reports differ from direct replay",
                    ));
                }
            }
            let mut row = json!(summary);
            row["ids"] = json!(ids);
            if self.detail {
                row["paths"] = json!(paths);
            }
            rows.push(row);
            progress.evaluated += 1;
            progress.covered += 1;
            progress.matched += 1;
            if progress.covered % 32 == 0 && progress.covered < progress.candidates {
                (control.progress)(progress.clone());
            }
        }
        progress.complete = progress.evaluated == progress.candidates;
        progress.cancelled = !progress.complete && stop();
        (control.progress)(progress.clone());
        let mut out = json!(progress);
        out["prepare_us"] = json!(prepared.as_micros());
        out["evaluate_us"] = json!(elapsed.as_micros());
        out["verified"] = json!(if self.verify { progress.evaluated } else { 0 });
        out["rows"] = Value::Array(rows);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recheck_accepts_adjacent_non_critical_totals() {
        let mut direct = Summary::default();
        direct.non_critical[1] = 150_000.0;
        let mut batch = direct.clone();
        batch.non_critical[1] = 150_000.000_000_000_03;
        compare(&batch, &direct, &[[0; 5]; 4]).unwrap();
    }

    #[test]
    fn recheck_rejects_damage_and_branch_mismatches() {
        let mut direct = Summary::default();
        direct.non_critical[1] = 150_000.0;
        let mut batch = direct.clone();
        batch.non_critical[1] += 0.000_001;
        let ids = [[0; 5]; 4];
        assert!(compare(&batch, &direct, &ids).is_err());

        let mut batch = direct.clone();
        batch.branches += 1;
        assert!(compare(&batch, &direct, &ids).is_err());
    }
}
