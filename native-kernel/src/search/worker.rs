use super::{
    domains::{Domain, Layout},
    objective::Objective,
    progress::Monitor,
    Row, SearchProgress, SearchRequest, Top,
};
use crate::{
    dsl::Scratch,
    panel::{Panel, Piece},
    Failure, Result,
};
use std::thread;

pub(super) struct Job<'a> {
    pub request: &'a SearchRequest,
    pub objective: &'a Objective,
    pub monitor: &'a Monitor<'a>,
    pub grouped: bool,
    pub bounds: bool,
}

impl Job<'_> {
    pub fn run(&self, layouts: &[Layout<'_>]) -> Result<Top> {
        if layouts.len() == 1 {
            return self.solve(&layouts[0]);
        }
        let mut best = Top::new(self.request.limit);
        thread::scope(|scope| {
            let mut workers = Vec::new();
            for layout in layouts {
                let handle = thread::Builder::new()
                    .spawn_scoped(scope, || self.solve(layout))
                    .map_err(|error| {
                        self.monitor.fail();
                        Failure::new("search", "threads", error.to_string())
                    })?;
                workers.push(handle);
            }
            for handle in workers {
                for row in handle
                    .join()
                    .map_err(|_| Failure::new("search", "worker", "thread failed"))??
                    .rows
                {
                    best.offer(row);
                }
            }
            Ok(best)
        })
    }

    fn solve(&self, layout: &Layout<'_>) -> Result<Top> {
        let mut w = Worker {
            job: self,
            layout,
            groups: [0; 5],
            chosen: [0; 5],
            gear: Vec::with_capacity(5),
            pending: SearchProgress::default(),
            best: Top::new(self.request.limit),
            scratch: Scratch::default(),
        };
        let total = layout.widths.iter().product();
        if let Err(error) = w.sets(0, total, layout.masks) {
            self.monitor.fail();
            return Err(error);
        }
        self.monitor.update(&mut w.pending, true);
        Ok(w.best)
    }

    fn eligible(&self, lo: &Panel, hi: &Panel) -> bool {
        self.request.constraint.intersects(lo, hi)
            && self
                .objective
                .panel_goal()
                .is_none_or(|goal| goal.intersects(lo, hi))
    }
}

struct Worker<'a> {
    job: &'a Job<'a>,
    layout: &'a Layout<'a>,
    groups: [usize; 5],
    chosen: [usize; 5],
    gear: Vec<&'a Piece>,
    pending: SearchProgress,
    best: Top,
    scratch: Scratch,
}

impl<'a> Worker<'a> {
    fn domain(&self, slot: usize) -> &'a Domain<'a> {
        &self.layout.domains[slot][self.groups[slot]]
    }

    fn covered(&mut self, n: usize) {
        self.pending.covered += n;
        self.job.monitor.update(&mut self.pending, false);
    }

    /// Choose one set per slot first. No bound mixes the pieces of two
    /// sets, or assumes that two- and four-piece effects are additive.
    fn sets(&mut self, depth: usize, count: usize, mut masks: [u8; 5]) -> Result<()> {
        if self.job.monitor.stop() {
            return Ok(());
        }
        if !self.job.grouped {
            return self.builds(0, count);
        }
        if !self.job.request.constraint.set_mode.reachable(masks) {
            self.pending.pruned_by_set += count;
            self.covered(count);
            return Ok(());
        }
        if depth == 5 {
            return self.builds(0, count);
        }
        if self.layout.domains[depth].is_empty() {
            return self.sets(depth + 1, count, masks);
        }
        let rest = count / self.layout.widths[depth];
        for (index, domain) in self.layout.domains[depth].iter().enumerate() {
            if self.job.monitor.stop() {
                break;
            }
            self.groups[depth] = index;
            masks[depth] = domain.mask;
            self.sets(depth + 1, rest * domain.pieces.len(), masks)?;
        }
        Ok(())
    }

    fn select(&mut self, depth: usize, high: bool) {
        self.gear.clear();
        for i in 0..5 {
            if self.layout.domains[i].is_empty() {
                continue;
            }
            let domain = self.domain(i);
            self.gear.push(if i < depth {
                domain.pieces[self.chosen[i]]
            } else {
                domain.endpoint(high)
            });
        }
    }

    fn prune(&mut self, depth: usize, count: usize) -> Result<bool> {
        let obj = self.job.objective;
        self.select(depth, false);
        let lo = obj.base().equip(&self.gear, None)?;
        self.select(depth, true);
        let hi = obj.base().equip(&self.gear, None)?;
        if !self.job.eligible(&lo, &hi) {
            self.pending.pruned_by_stats += count;
        } else if let (Some(goal), Some(worst)) = (obj.panel_goal(), self.best.cutoff()) {
            let inferior = if obj.ascending() {
                goal.metric.read(&lo) > worst
            } else {
                goal.metric.read(&hi) < worst
            };
            if !inferior {
                return Ok(false);
            }
            self.pending.pruned_by_rank += count;
        } else {
            return Ok(false);
        }
        self.covered(count);
        Ok(true)
    }

    fn builds(&mut self, mut depth: usize, count: usize) -> Result<()> {
        while depth < 5
            && (self.layout.domains[depth].is_empty() || self.domain(depth).pieces.len() == 1)
        {
            self.chosen[depth] = 0;
            depth += 1;
        }
        if depth == 5 {
            return self.evaluate();
        }
        if self.job.bounds && self.prune(depth, count)? {
            return Ok(());
        }
        let width = self.domain(depth).pieces.len();
        for i in 0..width {
            if self.job.monitor.stop() {
                break;
            }
            self.chosen[depth] = i;
            self.builds(depth + 1, count / width)?;
        }
        Ok(())
    }

    fn evaluate(&mut self) -> Result<()> {
        self.select(5, false);
        let mode = &self.job.request.constraint.set_mode;
        let mut ids = [None; 5];
        let mut masks = [0; 5];
        for piece in &self.gear {
            ids[piece.slot as usize] = Some(piece.id);
            if !self.job.grouped {
                masks[piece.slot as usize] = mode.mask(&piece.set);
            }
        }
        if !self.job.grouped && !mode.reachable(masks) {
            self.pending.pruned_by_set += 1;
            self.covered(1);
            return Ok(());
        }
        let obj = self.job.objective;
        let context = |error: Failure| error.at(super::candidate_path(&ids));
        let panel = obj.base().equip(&self.gear, None).map_err(context)?;
        self.pending.evaluated += 1;
        if self.job.eligible(&panel, &panel) {
            let value = obj
                .batch(
                    &self.gear,
                    panel,
                    self.job.request.verify,
                    &mut self.scratch,
                )
                .map_err(context)?;
            self.pending.matched += 1;
            self.best.offer(Row {
                ids,
                value,
                ascending: obj.ascending(),
            });
        }
        self.covered(1);
        Ok(())
    }
}
