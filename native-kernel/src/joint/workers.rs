use super::{
    batch::{Evaluator, Summary},
    catalog::Catalog,
    space::{Cursor, Space},
    JointRequest, TeamIds,
};
use crate::{Failure, Result, SearchControl, SearchProgress};
use std::{
    cmp::Ordering,
    collections::BinaryHeap,
    sync::{
        atomic::{AtomicBool, Ordering as AtomicOrdering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};

pub(super) struct Row {
    pub ids: TeamIds,
    pub value: f64,
    pub summary: Summary,
}

impl PartialEq for Row {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.ids == other.ids
    }
}
impl Eq for Row {}
impl PartialOrd for Row {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Row {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .value
            .partial_cmp(&self.value)
            .expect("finite objective")
            .then_with(|| self.ids.cmp(&other.ids))
    }
}

fn offer(rows: &mut BinaryHeap<Row>, row: Row, limit: usize) {
    if rows.len() < limit {
        rows.push(row);
    } else if row < *rows.peek().unwrap() {
        *rows.peek_mut().unwrap() = row;
    }
}

struct State<'a> {
    next: Cursor<'a>,
    issued: usize,
    progress: SearchProgress,
    last: Instant,
}

struct Job<'a> {
    request: &'a JointRequest,
    catalog: &'a Catalog<'a>,
    control: &'a SearchControl<'a>,
    started: Instant,
    budget: Option<Duration>,
    failed: AtomicBool,
    check_panels: bool,
    state: Mutex<State<'a>>,
}

impl Job<'_> {
    fn stop(&self) -> bool {
        self.failed.load(AtomicOrdering::Relaxed)
            || self.control.cancelled.load(AtomicOrdering::Acquire)
            || self
                .budget
                .is_some_and(|limit| self.started.elapsed() >= limit)
    }

    fn issue(&self) -> Option<TeamIds> {
        let mut state = self.state.lock().expect("joint search state");
        if self
            .request
            .max_evaluations
            .is_some_and(|limit| state.issued >= limit)
        {
            return None;
        }
        let ids = state.next.next(|| self.stop())?;
        state.issued += 1;
        Some(ids)
    }

    fn record(&self, matched: bool) {
        let mut state = self.state.lock().expect("joint search state");
        state.progress.evaluated += 1;
        state.progress.matched += usize::from(matched);
        state.progress.pruned_by_set = state.next.pruned;
        state.progress.covered = state.progress.evaluated + state.next.pruned;
        if state.progress.evaluated <= 4 || state.last.elapsed() >= Duration::from_millis(100) {
            (self.control.progress)(state.progress.clone());
            state.last = Instant::now();
        }
    }

    fn accept(&self, rows: &mut BinaryHeap<Row>, ids: TeamIds, summary: Summary) -> Result<()> {
        let value = self
            .request
            .value(&summary)
            .map_err(|e| e.at(format!("candidate{ids:?}")))?;
        offer(
            rows,
            Row {
                ids,
                value,
                summary,
            },
            self.request.limit.get(),
        );
        self.record(true);
        Ok(())
    }

    #[cfg(feature = "numeric")]
    fn dispatch(
        &self,
        backend: &mut dyn crate::numeric::JointScorer,
        pending: &mut Vec<crate::numeric::Candidate>,
        rows: &mut BinaryHeap<Row>,
    ) -> Result<()> {
        let ids: Vec<_> = pending.iter().map(|row| row.ids).collect();
        let summaries = backend.score_batch(std::mem::take(pending))?;
        if ids.len() != summaries.len() {
            return Err(Failure::new(
                "joint",
                "batch",
                format!(
                    "received {} scores for {} candidates",
                    summaries.len(),
                    ids.len()
                ),
            ));
        }
        for (ids, summary) in ids.into_iter().zip(summaries) {
            self.accept(rows, ids, summary)?;
        }
        Ok(())
    }

    fn worker(
        &self,
        #[cfg(feature = "numeric")] mut backend: Option<&mut dyn crate::numeric::JointScorer>,
    ) -> Result<BinaryHeap<Row>> {
        let mut evaluator = Evaluator::new(&self.request.team)?;
        let mut rows = BinaryHeap::new();
        #[cfg(feature = "numeric")]
        let mut pending = Vec::new();
        while let Some(ids) = self.issue() {
            let field = |e: Failure| e.at(format!("candidate{ids:?}"));
            let gear = self.catalog.select(&ids).map_err(field)?;
            if self.check_panels {
                let panels = evaluator.panels(&gear).map_err(field)?;
                if self
                    .request
                    .roles
                    .iter()
                    .zip(&panels)
                    .any(|(role, p)| !role.constraint.accepts_team_panel(p))
                {
                    self.record(false);
                    continue;
                }
            }
            #[cfg(feature = "numeric")]
            if let Some(device) = backend.as_deref_mut() {
                let Some(row) =
                    crate::numeric::candidate(&mut evaluator, &gear, ids, || self.stop())
                        .map_err(field)?
                else {
                    break;
                };
                pending.push(row);
                if pending.len() >= device.max_batch() {
                    self.dispatch(device, &mut pending, &mut rows)?;
                }
                continue;
            }
            let Some((summary, _)) = evaluator
                .score(&gear, false, || self.stop())
                .map_err(field)?
            else {
                break;
            };
            self.accept(&mut rows, ids, summary)?;
        }
        // A cancelled probability tree contributes nothing. All fully
        // resolved candidates already in the batch remain eligible.
        #[cfg(feature = "numeric")]
        if let Some(device) = backend {
            if !pending.is_empty() {
                self.dispatch(device, &mut pending, &mut rows)?;
            }
        }
        Ok(rows)
    }

    fn run(&self, workers: usize) -> Result<Vec<Row>> {
        if workers == 1 {
            return Ok(self
                .worker(
                    #[cfg(feature = "numeric")]
                    None,
                )?
                .into_sorted_vec());
        }
        thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 0..workers {
                let handle = thread::Builder::new()
                    .spawn_scoped(scope, || {
                        self.worker(
                            #[cfg(feature = "numeric")]
                            None,
                        )
                        .inspect_err(|_| self.failed.store(true, AtomicOrdering::Relaxed))
                    })
                    .map_err(|e| {
                        self.failed.store(true, AtomicOrdering::Relaxed);
                        Failure::new("joint", "threads", e.to_string())
                    })?;
                handles.push(handle);
            }
            let mut winners = BinaryHeap::new();
            for handle in handles {
                let rows = handle
                    .join()
                    .map_err(|_| Failure::new("joint", "worker", "thread failed"))??;
                for row in rows {
                    offer(&mut winners, row, self.request.limit.get());
                }
            }
            Ok(winners.into_sorted_vec())
        })
    }
}

pub(super) struct Outcome {
    pub rows: Vec<Row>,
    pub progress: SearchProgress,
    pub pruned_nodes: usize,
    pub workers: usize,
    pub elapsed: Duration,
}

pub(super) fn search(
    request: &JointRequest,
    catalog: &Catalog<'_>,
    space: &Space<'_>,
    control: &SearchControl<'_>,
    #[cfg(feature = "numeric")] backend: Option<&mut dyn crate::numeric::JointScorer>,
) -> Result<Outcome> {
    let requested = request.threads.map_or(1, |n| usize::from(n.get()));
    #[cfg(feature = "numeric")]
    let requested = if backend.is_some() { 1 } else { requested };
    let workers = requested
        .min(space.total.unwrap_or(requested))
        .min(request.max_evaluations.unwrap_or(requested))
        .max(1);
    let progress = SearchProgress {
        candidates: space.total.unwrap_or(0),
        candidate_space_known: Some(space.total.is_some()),
        ..SearchProgress::default()
    };
    (control.progress)(progress.clone());
    let started = Instant::now();
    let job = Job {
        request,
        catalog,
        control,
        started,
        budget: request.time_limit_ms.map(Duration::from_millis),
        failed: AtomicBool::new(false),
        check_panels: request
            .roles
            .iter()
            .any(|r| r.constraint.has_panel_limits()),
        state: Mutex::new(State {
            next: Cursor::new(space),
            issued: 0,
            progress,
            last: started,
        }),
    };
    #[cfg(feature = "numeric")]
    let rows = match backend {
        Some(device) => job.worker(Some(device))?.into_sorted_vec(),
        None => job.run(workers)?,
    };
    #[cfg(not(feature = "numeric"))]
    let rows = job.run(workers)?;
    let elapsed = started.elapsed();
    let state = job.state.into_inner().expect("joint search state");
    let mut progress = state.progress;
    progress.pruned_by_set = state.next.pruned;
    progress.covered = progress.evaluated + state.next.pruned;
    // Reserving a job does not prove that it finished. A cancellation
    // during a stochastic tree leaves the entire candidate unevaluated.
    progress.complete = progress.evaluated == state.issued
        && (state.next.exhausted || space.total == Some(progress.covered));
    progress.cancelled = !progress.complete && control.cancelled.load(AtomicOrdering::Acquire);
    progress.timed_out =
        !progress.complete && !progress.cancelled && job.budget.is_some_and(|b| elapsed >= b);
    Ok(Outcome {
        rows,
        progress,
        pruned_nodes: state.next.pruned_nodes,
        workers,
        elapsed,
    })
}
