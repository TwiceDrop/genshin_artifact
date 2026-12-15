mod domains;
pub(crate) mod filters;
mod objective;
mod progress;
mod worker;

use crate::{
    dsl::Scratch,
    error::finite,
    input::Input,
    panel::{affix, pieces, Piece},
    Failure, Result,
};
use filters::{Constraints, Filter, InventoryItem, SetMode};
pub(crate) use objective::Objective;
pub use progress::{SearchControl, SearchProgress};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashMap},
    num::NonZeroU8,
    time::Instant,
};

#[derive(Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum Algorithm {
    #[default]
    Exhaustive,
    Bounded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SearchRequest {
    input: Input,
    source: Option<String>,
    goal: Option<Value>,
    inventory: Vec<InventoryItem>,
    limit: usize,
    verify: bool,
    #[serde(default)]
    allow_partial: bool,
    #[serde(default)]
    constraint: Constraints,
    filter: Option<Filter>,
    #[serde(default)]
    algorithm: Algorithm,
    threads: Option<NonZeroU8>,
    time_limit_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
struct Row {
    ids: [Option<u64>; 5],
    value: f64,
    #[serde(skip)]
    ascending: bool,
}

fn candidate_path(ids: &[Option<u64>; 5]) -> String {
    let labels = ids.map(|id| id.map_or_else(|| "null".to_owned(), |n| n.to_string()));
    format!("candidate[{}]", labels.join(", "))
}

// The greatest row in the heap is the first one to evict. Equal scores are
// always ordered by flower, feather, sands, goblet and circlet identifier.
impl Eq for Row {}
impl Ord for Row {
    fn cmp(&self, other: &Self) -> Ordering {
        let value = self.value.partial_cmp(&other.value).expect("finite score");
        self.ascending
            .cmp(&other.ascending)
            .then(if self.ascending {
                value
            } else {
                value.reverse()
            })
            .then_with(|| self.ids.cmp(&other.ids))
    }
}
impl PartialOrd for Row {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct Top {
    rows: BinaryHeap<Row>,
    limit: usize,
}

impl Top {
    fn new(limit: usize) -> Self {
        Self {
            rows: BinaryHeap::new(),
            limit,
        }
    }
    fn cutoff(&self) -> Option<f64> {
        if self.rows.len() < self.limit {
            None
        } else {
            self.rows.peek().map(|row| row.value)
        }
    }
    fn offer(&mut self, row: Row) {
        if self.rows.len() < self.limit {
            self.rows.push(row);
        } else if row < *self.rows.peek().unwrap() {
            *self.rows.peek_mut().unwrap() = row;
        }
    }
}

impl SearchRequest {
    pub fn search(&self, control: &SearchControl<'_>) -> Result<Value> {
        let started = Instant::now();
        if self.limit == 0 {
            return Err(Failure::new(
                "input",
                "limit",
                "expected a positive result count",
            ));
        }
        let objective =
            Objective::compile(&self.input, self.source.as_deref(), self.goal.as_ref())?;
        let min_level = objective.panel_goal().and_then(|g| g.min_level);
        let all = Filter::default();
        let filter = self.filter.as_ref().unwrap_or(&all);
        let current = &self.input.character.name;
        let inventory: Vec<_> = self
            .inventory
            .iter()
            .filter(|item| {
                min_level.is_none_or(|n| item.artifact.level >= n) && filter.accepts(item, current)
            })
            .map(|item| item.artifact.clone())
            .collect();
        let gear = pieces(&inventory).map_err(|e| e.at("inventory"))?;
        let mut pools: [Vec<&Piece>; 5] = std::array::from_fn(|_| Vec::new());
        for item in &gear {
            pools[item.slot as usize].push(item);
        }
        // Only an empty slot is omitted. Real alternatives never compete
        // against an unequipped choice, even if their score would be lower.
        let partial = self.allow_partial && objective.allows_partial_gear();
        let total = pools
            .iter()
            .filter(|pool| !partial || !pool.is_empty())
            .try_fold(1usize, |total, pool| total.checked_mul(pool.len()))
            .ok_or_else(|| Failure::new("search", "inventory", "candidate count overflow"))?;
        let threads = self.threads.map_or(1, |n| usize::from(n.get()));
        let optimized = matches!(self.algorithm, Algorithm::Bounded);
        let bounds = optimized
            && objective.base().supports_panel_bounds()
            && (self.constraint.needs_intervals() || objective.panel_goal().is_some());
        let mode = &self.constraint.set_mode;
        let grouped = bounds || (optimized && !matches!(mode, SetMode::Any));
        let layouts = if total == 0 {
            Vec::new()
        } else {
            domains::partitions(pools, threads, mode, grouped, bounds)
        };
        let prepared = started.elapsed();
        let monitor = progress::Monitor::new(self, control, started, total);
        let batch = Instant::now();
        let best = worker::Job {
            request: self,
            objective: &objective,
            monitor: &monitor,
            grouped,
            bounds,
        }
        .run(&layouts)?;
        let elapsed = batch.elapsed();
        let returning = Instant::now();
        let rows = best.rows.into_sorted_vec();
        let by_id: HashMap<_, _> = gear.iter().map(|item| (item.id, item)).collect();
        let mut scratch = Scratch::default();
        let mut results = Vec::with_capacity(rows.len());
        for row in rows {
            let selected: Vec<_> = row.ids.iter().flatten().map(|id| by_id[id]).collect();
            let exact = objective
                .exact(&selected, None, &mut scratch)
                .map_err(|e| e.at(candidate_path(&row.ids)))?;
            if exact != row.value {
                return Err(Failure::new(
                    "compare",
                    candidate_path(&row.ids),
                    format!("search {} differs from detail {exact}", row.value),
                ));
            }
            let mut result = json!(row);
            if objective.panel_goal().is_some() {
                result["panel"] = objective.base().equip(&selected, None)?.describe(current);
            }
            results.push(result);
        }
        let progress = monitor.finish();
        let mut out = json!(progress);
        out["matched_is_exact"] = json!(progress.complete && progress.pruned_by_rank == 0);
        out["verified"] = json!(if self.verify && objective.panel_goal().is_none() {
            progress.matched
        } else {
            0
        });
        out["rechecked"] = json!(results.len());
        out["rows"] = Value::Array(results);
        out["threads_used"] = json!(layouts.len());
        out["prepare_us"] = json!(prepared.as_micros());
        out["evaluate_us"] = json!(elapsed.as_micros());
        out["return_us"] = json!(returning.elapsed().as_micros());
        Ok(out)
    }
}

pub fn score(input: &Input, source: Option<&str>, goal: Option<&Value>) -> Result<Value> {
    let objective = Objective::compile(input, source, goal)?;
    let gear = pieces(&input.artifacts)?;
    let value = objective.exact(
        &gear.iter().collect::<Vec<_>>(),
        None,
        &mut Scratch::default(),
    )?;
    Ok(json!({"value":value}))
}

pub fn gain(
    input: &Input,
    source: Option<&str>,
    goal: Option<&Value>,
    stat: &str,
    step: f64,
    count: usize,
) -> Result<Value> {
    let key = affix(stat)?;
    let objective = Objective::compile(input, source, goal)?;
    let gear = pieces(&input.artifacts)?;
    let selected: Vec<_> = gear.iter().collect();
    let mut scratch = Scratch::default();
    let base = objective.exact(&selected, None, &mut scratch)?;
    let mut points = Vec::new();
    for n in 1..=count {
        let amount = finite("gain", "amount", step * n as f64)?;
        let value = objective.exact(&selected, Some((key, amount)), &mut scratch)?;
        let delta = finite("gain", "delta", value - base)?;
        let relative = if base == 0. {
            None
        } else {
            Some(finite("gain", "relative", delta / base)?)
        };
        points.push(json!({"amount":amount,"value":value,"delta":delta,"relative":relative}));
    }
    Ok(json!({"base":base,"stat":stat,"points":points}))
}
