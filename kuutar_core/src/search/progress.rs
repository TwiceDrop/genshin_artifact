use super::SearchRequest;
use serde::Serialize;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

/// Shared with the embedding application. Notifications are serialized,
/// including when several worker threads finish batches simultaneously.
pub struct SearchControl<'a> {
    pub cancelled: &'a AtomicBool,
    pub progress: &'a (dyn Fn(SearchProgress) + Sync),
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SearchProgress {
    /// A completed budget point or dynamic-score stage, when applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Box<serde_json::Value>>,
    pub candidates: usize,
    /// Joint inventories may exceed the machine integer range. In that
    /// case candidates is zero and only the completed work is counted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate_space_known: Option<bool>,
    pub covered: usize,
    pub evaluated: usize,
    pub matched: usize,
    /// Highest feasible team DPS under the selected critical-hit metric.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best_dps: Option<f64>,
    pub pruned_by_set: usize,
    pub pruned_by_stats: usize,
    pub pruned_by_rank: usize,
    pub complete: bool,
    pub cancelled: bool,
    pub timed_out: bool,
}

pub(super) struct Monitor<'a> {
    control: &'a SearchControl<'a>,
    started: Instant,
    budget: Option<Duration>,
    totals: Mutex<(SearchProgress, Instant)>,
    failed: AtomicBool,
    batch: usize,
}

impl<'a> Monitor<'a> {
    pub fn new(
        request: &SearchRequest,
        control: &'a SearchControl<'a>,
        started: Instant,
        total: usize,
    ) -> Self {
        let counts = SearchProgress {
            candidates: total,
            ..SearchProgress::default()
        };
        (control.progress)(counts.clone());
        Self {
            control,
            started,
            budget: request.time_limit_ms.map(Duration::from_millis),
            totals: Mutex::new((counts, Instant::now())),
            failed: AtomicBool::new(false),
            batch: (total / 256).clamp(32, 8192),
        }
    }

    fn expired(&self) -> bool {
        self.budget
            .is_some_and(|limit| self.started.elapsed() >= limit)
    }

    #[inline]
    pub fn stop(&self) -> bool {
        self.control.cancelled.load(Ordering::Acquire)
            || self.failed.load(Ordering::Relaxed)
            || self.expired()
    }

    pub fn fail(&self) {
        self.failed.store(true, Ordering::Relaxed);
    }

    #[inline]
    pub fn update(&self, next: &mut SearchProgress, flush: bool) {
        if next.covered == 0 || (!flush && next.covered < self.batch) {
            return;
        }
        self.append(next);
    }

    fn append(&self, next: &mut SearchProgress) {
        let mut shared = self.totals.lock().expect("search progress lock");
        let (totals, last) = &mut *shared;
        totals.covered += next.covered;
        totals.evaluated += next.evaluated;
        totals.matched += next.matched;
        totals.pruned_by_set += next.pruned_by_set;
        totals.pruned_by_stats += next.pruned_by_stats;
        totals.pruned_by_rank += next.pruned_by_rank;
        *next = SearchProgress::default();
        // Retain intermediate observations on small inventories, while
        // limiting UI callbacks on a multi-billion-candidate inventory.
        if totals.covered < totals.candidates
            && (totals.candidates <= 256 * 8192 || last.elapsed() >= Duration::from_millis(100))
        {
            (self.control.progress)(totals.clone());
            *last = Instant::now();
        }
    }

    pub fn finish(self) -> SearchProgress {
        let expired = self.expired();
        let (mut totals, _) = self.totals.into_inner().expect("search progress lock");
        totals.complete = totals.covered == totals.candidates;
        totals.cancelled = !totals.complete && self.control.cancelled.load(Ordering::Acquire);
        totals.timed_out = !totals.complete && expired && !totals.cancelled;
        (self.control.progress)(totals.clone());
        totals
    }
}
