//! Four roles draw from one shared artifact inventory.
pub(crate) mod batch;
pub(crate) mod catalog;
pub(crate) mod probability;
mod space;
mod workers;

use crate::{
    search::filters::{Constraints, Filter, InventoryItem},
    team::Team,
    Result, SearchControl,
};
use batch::{Summary, WeightedReport};
use catalog::Catalog;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    num::{NonZeroU8, NonZeroUsize},
    time::Instant,
};

/// Rows follow the rotation's role order. Columns are flower, feather,
/// sands, goblet and circlet, using the exact inventory identifiers.
pub(crate) type TeamIds = [[u64; 5]; 4];

/// Saved presets use either -1 or null for an unequipped slot. This type
/// applies only at the preset boundary; candidate IDs remain unsigned.
#[derive(Deserialize)]
#[serde(try_from = "Option<serde_json::Number>")]
struct SavedId(Option<u64>);

impl TryFrom<Option<serde_json::Number>> for SavedId {
    type Error = &'static str;

    fn try_from(raw: Option<serde_json::Number>) -> std::result::Result<Self, Self::Error> {
        match raw {
            None => Ok(Self(None)),
            Some(id) if id.as_i64() == Some(-1) => Ok(Self(None)),
            Some(id) => id
                .as_u64()
                .map(|n| Self(Some(n)))
                .ok_or("invalid initial_ids slot"),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Role {
    #[serde(default)]
    filter: Filter,
    #[serde(default)]
    constraint: Constraints,
    #[serde(default)]
    locked_ids: Vec<u64>,
    #[serde(default)]
    lock_current: bool,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Objective {
    #[default]
    Damage,
    Dps,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Metric {
    #[default]
    Expectation,
    Critical,
    NonCritical,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JointRequest {
    team: Team,
    inventory: Vec<InventoryItem>,
    #[serde(default)]
    roles: [Role; 4],
    #[serde(default)]
    filter: Filter,
    #[serde(default)]
    objective: Objective,
    #[serde(default)]
    metric: Metric,
    #[serde(alias = "result_count")]
    limit: NonZeroUsize,
    minimum_artifact_level: Option<u8>,
    initial_ids: Option<[Option<Vec<SavedId>>; 4]>,
    max_evaluations: Option<usize>,
    #[serde(alias = "search_duration_ms")]
    time_limit_ms: Option<u64>,
    threads: Option<NonZeroU8>,
    #[serde(default)]
    detail: bool,
}

fn thread_error(field: impl Into<String>, panic: Box<dyn std::any::Any + Send>) -> crate::Failure {
    let reason = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("thread panicked with a non-string payload");
    crate::Failure::new("joint", field, reason)
}

impl JointRequest {
    fn current(&self, role: usize, slot: usize) -> Option<u64> {
        match &self.initial_ids {
            Some(rows) => rows[role].as_ref()?.get(slot)?.0,
            None => self.team.profiles[role]
                .artifacts
                .iter()
                .find(|a| a.slot as usize == slot)
                .map(|a| a.id),
        }
    }

    fn objective_and_dps(&self, summary: &Summary) -> Result<(f64, f64)> {
        let score = match self.metric {
            Metric::Expectation => summary.damage,
            Metric::Critical => summary.critical.iter().sum(),
            Metric::NonCritical => summary.non_critical.iter().sum(),
        };
        let dps = crate::error::finite("joint", "dps", score / summary.duration)?;
        let objective = match self.objective {
            Objective::Damage => score,
            Objective::Dps => dps,
        };
        Ok((objective, dps))
    }

    fn row(&self, ids: &TeamIds, summary: &Summary, paths: Vec<WeightedReport>) -> Result<Value> {
        let mut row = json!(summary);
        row["ids"] = json!(ids);
        row["value"] = json!(self.objective_and_dps(summary)?.0);
        if self.detail {
            row["paths"] = json!(paths);
        }
        Ok(row)
    }

    fn baseline(&self, catalog: &Catalog<'_>, control: &SearchControl<'_>) -> Result<Value> {
        let mut ids = [[0; 5]; 4];
        if self.initial_ids.as_ref().is_some_and(|rows| {
            rows.iter()
                .any(|items| items.as_ref().is_none_or(|v| v.len() != 5))
        }) {
            return Ok(Value::Null);
        }
        for (r, row) in ids.iter_mut().enumerate() {
            for (k, slot) in row.iter_mut().enumerate() {
                let Some(id) = self.current(r, k) else {
                    return Ok(Value::Null);
                };
                if !catalog.contains(id) {
                    return Ok(Value::Null);
                }
                *slot = id;
            }
        }
        catalog.select(&ids).map_err(|e| e.at("baseline"))?;
        let Some((summary, paths)) =
            batch::reference(&catalog.team(&self.team, &ids), self.detail, || {
                control.cancelled.load(std::sync::atomic::Ordering::Acquire)
            })?
        else {
            return Ok(Value::Null);
        };
        self.row(&ids, &summary, paths)
    }

    pub fn run(&self, control: &SearchControl<'_>) -> Result<Value> {
        self.execute(
            control,
            #[cfg(feature = "numeric")]
            None,
        )
    }

    #[cfg(feature = "numeric")]
    pub(crate) fn run_with_backend(
        &self,
        control: &SearchControl<'_>,
        backend: &mut dyn crate::numeric::JointScorer,
    ) -> Result<Value> {
        self.execute(control, Some(backend))
    }

    /// Keep the scoring thread limit and the exact ranking. Contiguous
    /// chunks are joined in order, including after a partial search.
    fn recheck(
        &self,
        catalog: &Catalog<'_>,
        rows: &[workers::Row],
        threads: usize,
    ) -> Result<Vec<Value>> {
        let verify = |chunk: &[workers::Row]| -> Result<Vec<Value>> {
            let mut results = Vec::with_capacity(chunk.len());
            for row in chunk {
                let (direct, paths) =
                    batch::reference(&catalog.team(&self.team, &row.ids), self.detail, || false)?
                        .unwrap();
                batch::compare(&row.summary, &direct, &row.ids)?;
                results.push(self.row(&row.ids, &direct, paths)?);
            }
            Ok(results)
        };
        if threads == 1 || rows.len() < 2 {
            return verify(rows);
        }
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            let width = rows.len().div_ceil(threads);
            for (i, chunk) in rows.chunks(width).enumerate() {
                let start = i * width;
                let field = format!("recheck[{start}..{}]", start + chunk.len());
                let handle = std::thread::Builder::new()
                    .spawn_scoped(scope, move || verify(chunk))
                    .map_err(|e| crate::Failure::new("joint", &field, e.to_string()))?;
                handles.push((field, handle));
            }
            let mut results = Vec::with_capacity(rows.len());
            for (field, handle) in handles {
                results.extend(handle.join().map_err(|err| thread_error(field, err))??);
            }
            Ok(results)
        })
    }

    fn execute(
        &self,
        control: &SearchControl<'_>,
        #[cfg(feature = "numeric")] backend: Option<&mut dyn crate::numeric::JointScorer>,
    ) -> Result<Value> {
        let start = Instant::now();
        let catalog = Catalog::new(&self.inventory)?;
        let space = space::Space::new(self, &catalog)?;
        let baseline = self.baseline(&catalog, control)?;
        let prepared = start.elapsed();
        let outcome = workers::search(
            self,
            &catalog,
            &space,
            control,
            #[cfg(feature = "numeric")]
            backend,
        )?;
        let returning = Instant::now();
        let results = self.recheck(&catalog, &outcome.rows, outcome.workers)?;
        let p = outcome.progress;
        let reason = if p.complete {
            "exhausted"
        } else if p.cancelled {
            "cancelled"
        } else if p.timed_out {
            "time_limit"
        } else {
            "evaluation_limit"
        };
        let mut response = json!(p);
        response["objective"] = json!(self.objective);
        response["metric"] = json!(self.metric);
        response["search_complete"] = json!(p.complete);
        response["global_optimum"] = json!(p.complete && !results.is_empty());
        response["search_stop_reason"] = json!(reason);
        response["evaluated_teams"] = json!(p.evaluated);
        response["feasible_teams"] = json!(p.matched);
        response["legal_teams"] = json!(p.complete.then_some(p.matched));
        response["pruned_nodes"] = json!(outcome.pruned_nodes);
        response["threads_used"] = json!(outcome.workers);
        response["baseline"] = baseline;
        response["rechecked"] = json!(results.len());
        response["results"] = Value::Array(results);
        response["prepare_us"] = json!(prepared.as_micros());
        response["evaluate_us"] = json!(outcome.elapsed.as_micros());
        response["return_us"] = json!(returning.elapsed().as_micros());
        (control.progress)(p);
        Ok(response)
    }
}
