use super::{
    batch::{Evaluator, Summary},
    catalog::Catalog,
    space::{Cursor, Space},
    JointRequest, TeamIds,
};
use crate::{roster::ranges::Ranges, Failure, Result, SearchControl, SearchProgress};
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

#[derive(Default)]
struct Worker<'a> {
    evaluator: Option<Evaluator<'a>>,
    rows: BinaryHeap<Row>,
}

struct State<'a> {
    next: Cursor<'a>,
    issued: usize,
    progress: SearchProgress,
    last: Instant,
    // Physical device dispatches can end at a feedback boundary. Keep
    // progress notifications aligned to a logical batch across rounds.
    deferred: Vec<SearchProgress>,
    batch_fill: usize,
}

struct Job<'a> {
    request: &'a JointRequest,
    catalog: &'a Catalog<'a>,
    control: &'a SearchControl<'a>,
    started: Instant,
    budget: Option<Duration>,
    failed: AtomicBool,
    ranges: Vec<(usize, Ranges<'a>)>,
    batch_size: usize,
    state: Mutex<State<'a>>,
}

impl<'a> Job<'a> {
    fn stop(&self) -> bool {
        self.failed.load(AtomicOrdering::Relaxed)
            || self.control.cancelled.load(AtomicOrdering::Acquire)
            || self
                .budget
                .is_some_and(|limit| self.started.elapsed() >= limit)
    }

    fn issue(&self) -> Option<(TeamIds, bool)> {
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
        Some((ids, state.next.seeking_feasible()))
    }

    fn record(&self, ids: &TeamIds, scored: Option<(f64, f64)>, penalty: Option<f64>) {
        let mut state = self.state.lock().expect("joint search state");
        state.progress.evaluated += 1;
        if let Some((value, dps)) = scored {
            let best = state.progress.best_dps;
            state.progress.best_dps = Some(best.map_or(dps, |old| old.max(dps)));
            state.progress.matched += 1;
            state.next.scored(ids, value);
        } else if let Some(gap) = penalty {
            state.next.rejected(*ids, gap);
        }
        state.progress.pruned_by_set = state.next.pruned;
        state.progress.covered = state.progress.evaluated + state.next.pruned;
        if state.progress.evaluated <= 4
            || (scored.is_some() && state.progress.matched == 1)
            || state.last.elapsed() >= Duration::from_millis(100)
        {
            let snapshot = state.progress.clone();
            if self.batch_size <= 1 {
                (self.control.progress)(snapshot);
            } else {
                state.deferred.push(snapshot);
            }
            state.last = Instant::now();
        }
        if self.batch_size > 1 && scored.is_some() {
            state.batch_fill += 1;
            if state.batch_fill == self.batch_size {
                state.batch_fill = 0;
            }
        }
        if !state.deferred.is_empty() && (state.batch_fill == 0 || scored.is_none()) {
            for snapshot in state.deferred.drain(..) {
                (self.control.progress)(snapshot);
            }
        }
    }

    fn accept(&self, rows: &mut BinaryHeap<Row>, ids: TeamIds, summary: Summary) -> Result<()> {
        let (value, dps) = self
            .request
            .objective_and_dps(&summary)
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
        self.record(&ids, Some((value, dps)), None);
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
        worker: &mut Worker<'a>,
        #[cfg(feature = "numeric")] mut backend: Option<&mut dyn crate::numeric::JointScorer>,
    ) -> Result<()> {
        // Bind the rotation in parallel once per worker. Every score still
        // rebuilds its panels, effects and probability paths.
        let Worker { evaluator, rows } = worker;
        let evaluator = match evaluator {
            Some(plan) => plan,
            None => evaluator.insert(Evaluator::new(&self.request.team)?),
        };
        #[cfg(feature = "numeric")]
        let mut pending = Vec::new();
        #[cfg(feature = "numeric")]
        let mut remaining = if backend.is_some() {
            let fill = self.state.lock().expect("joint search state").batch_fill;
            self.batch_size - fill
        } else {
            0
        };
        while let Some((ids, seeking)) = self.issue() {
            let field = |e: Failure| e.at(format!("candidate{ids:?}"));
            let gear = self.catalog.select(&ids).map_err(field)?;
            // Both scoring backends use the same in-game card for eligibility.
            let pieces = |role: usize| std::array::from_fn::<_, 5, _>(|slot| &gear[role][slot]);
            if self.ranges.iter().any(|(r, range)| !range.accepts(&pieces(*r))) {
                let penalty = seeking.then(|| {
                    self.ranges.iter().map(|(r, range)| range.penalty(&pieces(*r))).sum()
                });
                self.record(&ids, None, penalty);
                continue;
            }
            #[cfg(feature = "numeric")]
            if let Some(device) = backend.as_deref_mut() {
                let Some(row) = crate::numeric::candidate(evaluator, &gear, ids, || self.stop())
                    .map_err(field)?
                else {
                    break;
                };
                pending.push(row);
                if pending.len() >= remaining {
                    self.dispatch(device, &mut pending, rows)?;
                    remaining = self.batch_size;
                }
                continue;
            }
            let Some((summary, _)) = evaluator
                .score(&gear, false, || self.stop())
                .map_err(field)?
            else {
                break;
            };
            self.accept(rows, ids, summary)?;
        }
        // A cancelled probability tree contributes nothing. All fully
        // resolved candidates already in the batch remain eligible.
        #[cfg(feature = "numeric")]
        if let Some(device) = backend {
            if !pending.is_empty() {
                self.dispatch(device, &mut pending, rows)?;
            }
        }
        Ok(())
    }

    fn run(&self, workers: &mut [Worker<'a>]) -> Result<()> {
        if let [only] = workers {
            return self.worker(
                only,
                #[cfg(feature = "numeric")]
                None,
            );
        }
        thread::scope(|scope| {
            let mut handles = Vec::new();
            for worker in workers {
                let handle = thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        self.worker(
                            worker,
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
            for (index, handle) in handles.into_iter().enumerate() {
                handle
                    .join()
                    .map_err(|err| super::thread_error(format!("worker[{index}]"), err))??;
            }
            Ok(())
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
    #[cfg(feature = "numeric")] mut backend: Option<&mut dyn crate::numeric::JointScorer>,
) -> Result<Outcome> {
    let bounds = request.roles.each_ref().map(|role| role.constraint.roster_bounds());
    let mut ranges = Vec::new();
    for (role, limits) in bounds.iter().enumerate() {
        if !limits.is_empty() {
            let range = Ranges::prepare(&request.team.profiles[role], limits)
                .map_err(|e| e.at(format!("team.profiles[{role}]")))?;
            ranges.push((role, range));
        }
    }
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
    #[cfg(feature = "numeric")]
    let batch_size = backend.as_ref().map_or(1, |d| d.max_batch());
    #[cfg(not(feature = "numeric"))]
    let batch_size = 1;
    let job = Job {
        batch_size,
        request,
        catalog,
        control,
        started,
        budget: request.time_limit_ms.map(Duration::from_millis),
        failed: AtomicBool::new(false),
        ranges,
        state: Mutex::new(State {
            next: Cursor::new(space),
            issued: 0,
            progress,
            last: started,
            deferred: Vec::new(),
            batch_fill: 0,
        }),
    };
    // Commit feedback in rounds independent of thread completion
    // order. Joining a CPU round (or flushing the device's final batch)
    // guarantees no outstanding work can change the next centre.
    let mut pool: Vec<_> = (0..workers).map(|_| Worker::default()).collect();
    loop {
        #[cfg(feature = "numeric")]
        match backend.as_deref_mut() {
            Some(device) => job.worker(&mut pool[0], Some(device))?,
            None => job.run(&mut pool)?,
        }
        #[cfg(not(feature = "numeric"))]
        job.run(&mut pool)?;
        if job.stop() {
            break;
        }
        let mut state = job.state.lock().expect("joint search state");
        if request.max_evaluations.is_some_and(|n| state.issued >= n)
            || space.total == Some(state.progress.covered)
            || !state.next.advance(|| job.stop())
            || job.stop()
        {
            break;
        }
    }
    let mut winners = BinaryHeap::new();
    for worker in pool {
        for row in worker.rows {
            offer(&mut winners, row, request.limit.get());
        }
    }
    let rows = winners.into_sorted_vec();
    let elapsed = started.elapsed();
    let state = job.state.into_inner().expect("joint search state");
    for snapshot in state.deferred {
        (control.progress)(snapshot);
    }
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
