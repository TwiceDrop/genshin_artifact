use super::{
    domains::{Blocks, Domain, Layout, Partitions},
    family::{Families, Step},
    objective::{Objective, Rank},
    progress::Monitor,
    Row, SearchProgress, SearchRequest, Top,
};
use crate::{
    dsl::Scratch,
    equipment::{EquipmentPrefix, SearchPanel},
    panel::{Panel, Piece},
    Failure, Result,
};
use std::{
    sync::atomic::{AtomicU64, Ordering},
    thread,
};

pub(super) struct Job<'a> {
    pub request: &'a SearchRequest,
    pub objective: &'a Objective,
    pub ranges: Option<&'a crate::roster::ranges::Ranges<'a>>,
    pub monitor: &'a Monitor<'a>,
    pub grouped: bool,
    pub bounds: bool,
    pub rank: Option<Rank<'a>>,
}

impl Job<'_> {
    pub fn run(&self, layouts: &Partitions<'_>) -> Result<Top> {
        let bound = AtomicU64::new(f64::NEG_INFINITY.to_bits());
        let solve = |index: usize| match layouts {
            Partitions::Families(layout, index, _) => {
                self.solve(layout, &bound, |w| w.family_scan(index))
            }
            Partitions::Dense(layout, blocks) => self.solve(layout, &bound, |w| w.scan(blocks)),
            Partitions::Tree(items) => {
                let layout = &items[index];
                self.solve(layout, &bound, |w| {
                    w.sets(0, layout.widths.iter().product(), layout.masks)
                })
            }
            Partitions::Groups(layout, blocks, depth) => {
                self.solve(layout, &bound, |w| w.group_scan(blocks, *depth))
            }
        };
        match layouts.workers() {
            0 => return Ok(Top::new(self.request.limit)),
            1 => return solve(0),
            _ => (),
        }
        thread::scope(|scope| {
            let mut workers = Vec::new();
            for index in 1..layouts.workers() {
                let handle = thread::Builder::new()
                    .spawn_scoped(scope, move || solve(index))
                    .map_err(|error| {
                        self.monitor.fail();
                        Failure::new("search", "threads", error.to_string())
                    })?;
                workers.push(handle);
            }
            let mut best = solve(0)?;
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

    fn solve<'a>(
        &'a self,
        layout: &'a Layout<'a>,
        bound: &'a AtomicU64,
        scan: impl FnOnce(&mut Worker<'a>) -> Result<()>,
    ) -> Result<Top> {
        let mut w = Worker {
            job: self,
            bound,
            layout,
            groups: [0; 5],
            chosen: [0; 5],
            gear: Vec::with_capacity(5),
            pending: SearchProgress::default(),
            best: Top::new(self.request.limit),
            scratch: Scratch::default(),
            panel: self.objective.base().search_panel(),
        };
        if let Err(error) = scan(&mut w) {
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
    bound: &'a AtomicU64,
    scratch: Scratch,
    panel: SearchPanel<'a>,
}

impl<'a> Worker<'a> {
    fn domain(&self, slot: usize) -> &'a Domain<'a> {
        &self.layout.domains[slot][self.groups[slot]]
    }

    fn covered(&mut self, n: usize) {
        self.pending.covered += n;
        self.job.monitor.update(&mut self.pending, false);
    }

    /// Filter by required-set membership. Domains used for panel bounds
    /// always contain one exact set, even for unrelated pieces.
    fn sets(&mut self, depth: usize, count: usize, mut masks: [u8; 5]) -> Result<()> {
        if self.job.monitor.stop() {
            return Ok(());
        }
        if !self.job.grouped {
            return self.builds(0, count);
        }
        let reachable = match &self.job.request.constraint.set_mode {
            super::SetMode::Selection(selection) => {
                let sets = (0..depth)
                    .filter(|&i| !self.layout.domains[i].is_empty())
                    .map(|i| &*self.domain(i).pieces[0].set);
                selection.reachable(sets, 5 - depth)
            }
            mode => mode.reachable(masks),
        };
        if !reachable {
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
        let lower = self.job.ranges.map(|r| (r, r.totals(&self.gear)));
        let lo = obj.base().equip(&self.gear, None)?;
        self.select(depth, true);
        let hi = obj.base().equip(&self.gear, None)?;
        if !self.job.eligible(&lo, &hi)
            || lower.is_some_and(|(r, low)| !r.intersects(&low, &r.totals(&self.gear)))
        {
            self.pending.pruned_by_stats += count;
        } else if let Some(goal) = obj.panel_goal() {
            let upper = if obj.ascending() {
                -goal.metric.read(&lo)
            } else {
                goal.metric.read(&hi)
            };
            if !self.inferior(upper, || self.minimum_ids(depth)) {
                return Ok(false);
            }
            self.pending.pruned_by_rank += count;
        } else {
            return Ok(false);
        }
        self.covered(count);
        Ok(true)
    }

    /// Within an exact-set domain, pieces are sorted by id. When no
    /// possible score beats the cutoff, only an earlier id tuple could
    /// displace the worst row. Never compare local ids to a remote score.
    fn minimum_ids(&self, depth: usize) -> [Option<u64>; 5] {
        std::array::from_fn(|i| {
            (!self.layout.domains[i].is_empty()).then(|| {
                let index = if i < depth { self.chosen[i] } else { 0 };
                self.domain(i).pieces[index].id
            })
        })
    }

    /// A full heap proves at least k distinct candidates attain this
    /// score. A stale bound only reduces pruning. Negating ascending
    /// scores makes both directions use the same strict comparison.
    fn inferior(&self, upper: f64, minimum_ids: impl FnOnce() -> [Option<u64>; 5]) -> bool {
        let current = self.bound.load(Ordering::Relaxed);
        let known = f64::from_bits(current);
        if upper < known {
            return true;
        }
        let Some(worst) = self.best.cutoff() else {
            return false;
        };
        let local = if self.job.objective.ascending() {
            -worst
        } else {
            worst
        };
        if local > known {
            let _ = self.bound.compare_exchange(
                current,
                local.to_bits(),
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
        }
        upper < local || (upper == local && minimum_ids() >= self.best.rows.peek().unwrap().ids)
    }

    /// A synthetic upper endpoint is never returned as a real candidate.
    /// An unavailable bound leaves every candidate in this subtree eligible.
    fn damage_pruned(&mut self, depth: usize) -> bool {
        let Some(plan) = self.job.rank else {
            return false;
        };
        if self.best.cutoff().is_none() {
            return false;
        }
        let upper = match plan {
            Rank::Monotone(plan) => {
                self.select(depth, true);
                let Ok(hi) = plan.base().equip(&self.gear, None) else { return false; };
                plan.damage_upper(&hi, &mut self.scratch).ok()
            }
            Rank::Interval(obj) => {
                // Certification requires all five slots to have choices.
                let corner = |high| std::array::from_fn::<_, 5, _>(|i| {
                    let domain = self.domain(i);
                    if i < depth { domain.pieces[self.chosen[i]] }
                    else { domain.endpoint(high) }
                });
                let (low, high) = (corner(false), corner(true));
                let Some([lo, hi]) = obj.base().equip_bounds(&low, &high) else { return false; };
                obj.range_upper(&low, &high, &lo, &hi, &mut self.scratch)
            }
        };
        upper.is_some_and(|v| self.inferior(v, || self.minimum_ids(depth)))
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
        if count >= 8 && self.job.rank.is_some() && self.damage_pruned(depth) {
            self.pending.pruned_by_rank += count;
            self.covered(count);
            return Ok(());
        }
        // Grouped builds already passed the set check, and any interval
        // pruning for this prefix was performed above.
        if depth == 4 && self.job.grouped {
            return self.circlets(&self.domain(depth).pieces).map(|_| ());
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

    /// Decode one exact-set prefix. Each remaining suffix stays on its
    /// owning worker, including the ordinary reachability and bound checks.
    fn group_scan(&mut self, blocks: &Blocks, depth: usize) -> Result<()> {
        let total: usize = self.layout.widths.iter().product();
        while let Some(range) = blocks.take() {
            for mut index in range {
                if self.job.monitor.stop() {
                    return Ok(());
                }
                let mut masks = self.layout.masks;
                let mut count = total;
                for i in (0..depth).rev() {
                    let n = self.layout.domains[i].len();
                    if n == 0 {
                        continue;
                    }
                    self.groups[i] = index % n;
                    index /= n;
                    let d = self.domain(i);
                    count = count / self.layout.widths[i] * d.pieces.len();
                    masks[i] = d.mask;
                }
                self.sets(depth, count, masks)?;
            }
        }
        Ok(())
    }

    /// A claimed range may begin or end within a row of circlets.
    fn scan(&mut self, blocks: &Blocks) -> Result<()> {
        let heads = &self.layout.domains[4][0].pieces;
        while let Some(mut range) = blocks.take() {
            while !range.is_empty() {
                let first = range.start % heads.len();
                let n = (heads.len() - first).min(range.len());
                let mut index = range.start / heads.len();
                for slot in (0..4).rev() {
                    let width = self.layout.widths[slot];
                    self.chosen[slot] = index % width;
                    index /= width;
                }
                if !self.circlets(&heads[first..first + n])? {
                    return Ok(());
                }
                range.start += n;
            }
        }
        Ok(())
    }

    /// Only add the final piece to the unfinished prefix. This preserves
    /// the exact order of all floating-point rolls, even with empty slots.
    #[inline]
    fn circlets(&mut self, heads: &[&'a Piece]) -> Result<bool> {
        self.select(5, false);
        let last = self.gear.len() - 1;
        let prefix = EquipmentPrefix::new(&self.gear[..last], heads.len());
        for &head in heads {
            if self.job.monitor.stop() {
                return Ok(false);
            }
            self.gear[last] = head;
            self.score(Some(&prefix))?;
        }
        Ok(true)
    }

    /// A family is the disjoint set of builds with one fixed pattern
    /// of repeated sets. Count by subtraction to avoid solving the
    /// singleton matching problem again on every rank-pruned subtree.
    fn family_scan(&mut self, index: &'a Families<'a>) -> Result<()> {
        let plan = self.job.rank.unwrap();
        let ceiling = self.job.request.constraint.has_ceiling();
        let mut stack = Vec::new();
        while let Some(family) = index.next() {
            if self.job.monitor.stop() {
                break;
            }
            let mut remaining = family.size;
            if let super::SetMode::Selection(selection) = &self.job.request.constraint.set_mode {
                // Free slots have distinct, unused sets. Only the fixed slots
                // can contribute a repeated set within this entire family.
                let repeated = (0..5)
                    .filter(|&i| family.free & (1 << i) == 0)
                    .map(|i| &*index.nodes[family.roots[i]].item.set);
                if !selection.reachable(repeated, 0) {
                    self.pending.pruned_by_set += remaining;
                    self.covered(remaining);
                    continue;
                }
            }
            stack.push(family.roots);
            while let Some(roots) = stack.pop() {
                if self.job.monitor.stop() {
                    // Only unfinished disjoint ranges are still unproven.
                    stack.push(roots);
                    for pending in stack.drain(..) {
                        remaining -= index.count(pending, family.free, family.blocked);
                    }
                    break;
                }
                let (slot, children, uniform) = match index.split_slot(&family, roots) {
                    Step::Split {
                        slot,
                        children,
                        uniform,
                    } => (slot, children, uniform),
                    Step::Empty => continue,
                    Step::Leaf => {
                        self.gear.clear();
                        self.gear.extend(roots.map(|id| index.nodes[id].item));
                        self.score(None)?;
                        remaining -= 1;
                        continue;
                    }
                };
                let high = roots.map(|id| &index.nodes[id].high);
                let low = || roots.map(|id| &index.nodes[id].low);
                let in_range = self.job.ranges.is_none_or(|r| {
                    r.intersects(&r.totals(&low()), &r.totals(&high))
                });
                let ranked = self.best.cutoff().is_some()
                    || self.bound.load(Ordering::Relaxed) != f64::NEG_INFINITY.to_bits();
                // A free assignment count can need another matching DP.
                // Prefer a cheaper rank proof when two or more slots are free.
                let test_rank = |eligible: bool| ranked && (eligible || family.free.count_ones() >= 2);
                let (eligible, upper) = match plan {
                    Rank::Monotone(plan) => {
                        if let Ok(hi) = self.panel.equip(&high, None) {
                            let eligible = in_range && if ceiling {
                                plan.base().equip(&low(), None)
                                    .map_or(true, |lo| self.job.eligible(&lo, hi))
                            } else { self.job.eligible(hi, hi) };
                            let upper = if !test_rank(eligible) { None }
                            else if uniform {
                                // All ordered rolls are fixed, even when the free
                                // singleton set names and artifact ids differ.
                                plan.score_prepared(&high, hi, false, &mut self.scratch).ok()
                            } else { plan.damage_upper(hi, &mut self.scratch).ok() };
                            (eligible, upper)
                        } else { (true, None) }
                    }
                    Rank::Interval(obj) => {
                        let low = low();
                        if let Some([lo, hi]) = obj.base().equip_bounds(&low, &high) {
                            let eligible = in_range && self.job.eligible(&lo, &hi);
                            let upper = if !test_rank(eligible) { None }
                            else if uniform {
                                // Evaluate the real ordered rolls, never the
                                // extrema of a weapon or conversion interval.
                                obj.exact(&high, None, &mut self.scratch).ok()
                                    .map(|v| if obj.ascending() { -v } else { v })
                            } else {
                                obj.range_upper(&low, &high, &lo, &hi, &mut self.scratch)
                            };
                            (eligible, upper)
                        } else { (true, None) }
                    }
                };
                if upper.is_some_and(|v| self.inferior(v, || roots.map(|id| Some(index.nodes[id].min_id)))) {
                    continue;
                }
                if !eligible {
                    let n = index.count(roots, family.free, family.blocked);
                    remaining -= n;
                    self.pending.pruned_by_stats += n;
                    self.covered(n);
                    continue;
                }
                for child in children.into_iter().rev() {
                    let mut next = roots;
                    next[slot] = child;
                    stack.push(next);
                }
            }
            self.pending.pruned_by_rank += remaining;
            self.covered(remaining);
        }
        Ok(())
    }

    fn evaluate(&mut self) -> Result<()> {
        self.select(5, false);
        let mode = &self.job.request.constraint.set_mode;
        if !self.job.grouped && !mode.accepts(&self.gear) {
            self.pending.pruned_by_set += 1;
            self.covered(1);
            return Ok(());
        }
        self.score(None)
    }

    fn score(&mut self, prefix: Option<&EquipmentPrefix>) -> Result<()> {
        let ids = || {
            let mut ids = [None; 5];
            for piece in &self.gear {
                ids[piece.slot as usize] = Some(piece.id);
            }
            ids
        };
        let obj = self.job.objective;
        let context = |error: Failure| error.at(super::candidate_path(&ids()));
        let panel = self.panel.equip(&self.gear, prefix).map_err(context)?;
        self.pending.evaluated += 1;
        if self.job.eligible(panel, panel)
            && self.job.ranges.is_none_or(|r| r.accepts(&self.gear))
        {
            let value = obj
                .batch(
                    &self.gear,
                    panel,
                    self.job.request.verify,
                    &mut self.scratch,
                )
                .map_err(context)?;
            self.pending.matched += 1;
            // Skip ID materialization for strictly worse scores only. Ties
            // still go through the canonical slot-by-slot heap comparison.
            let ascending = obj.ascending();
            if self.best.cutoff().is_none_or(|worst| {
                if ascending {
                    value <= worst
                } else {
                    value >= worst
                }
            }) {
                self.best.offer(Row {
                    ids: ids(),
                    value,
                    ascending,
                });
            }
        }
        self.covered(1);
        Ok(())
    }
}
