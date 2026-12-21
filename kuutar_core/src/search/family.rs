//! Exact partitions by which slots share an active set. Each singleton
//! chooses a distinct, otherwise unused set. Its envelope uses Empty to
//! avoid inventing a set bonus from the representative item.
mod tree;

use super::filters::SetMode;
use crate::{
    equipment::SetName,
    panel::{Piece, Stat},
};
use std::sync::atomic::{AtomicUsize, Ordering};

const FULL: u8 = 31;

pub(super) struct Node<'a> {
    pub high: Piece,
    pub low: Piece,
    pub item: &'a Piece,
    uniform: bool,
    children: Option<[usize; 2]>,
    pub min_id: u64,
    size: usize,
    span: f64,
    sets: u128,
    hist: Box<[usize]>,
}

#[derive(Clone, Copy)]
pub(super) struct Family {
    pub roots: [usize; 5],
    pub free: u8,
    pub blocked: u128,
    pub size: usize,
}

pub(super) enum Step {
    Empty,
    Leaf,
    Split {
        slot: usize,
        children: [usize; 2],
        uniform: bool,
    },
}

pub(super) struct Families<'a> {
    pub nodes: Vec<Node<'a>>,
    work: Vec<Family>,
    cursor: AtomicUsize,
    keys: usize,
    axes: Vec<(Stat, f64)>,
    chunk: usize,
}

fn key(p: &Piece) -> usize {
    match p.set {
        SetName::Known(id) => id as usize,
        _ => unreachable!(),
    }
}

fn contribution(p: &Piece, k: Stat) -> f64 {
    p.rolls
        .iter()
        .filter_map(|&(s, x)| (s == k).then_some(x))
        .sum()
}

/// The spread of a stat is only an ordering hint. Estimate its impact on
/// the actual objective around the mean rolls in each slot. The estimates
/// never enter an interval, candidate evaluation, tie break or eligibility test.
fn order_axes(
    objective: &super::objective::Objective,
    pools: &[Vec<&Piece>; 5],
    axes: &mut [(Stat, f64)],
) -> Option<()> {
    let centers = pools.each_ref().map(|pool| {
        let mut mid = pool[0].clone();
        mid.set = SetName::Empty;
        mid.rolls = axes
            .iter()
            .map(|&(stat, _)| {
                let average =
                    pool.iter().map(|p| contribution(p, stat)).sum::<f64>() / pool.len() as f64;
                (stat, average)
            })
            .collect();
        mid
    });
    let gear = centers.each_ref();
    let mut scratch = crate::dsl::Scratch::default();
    let base = objective.exact(&gear, None, &mut scratch).ok()?;
    let mut weights = Vec::with_capacity(axes.len());
    for &(stat, max) in axes.iter() {
        let diff = (objective
            .exact(&gear, Some((stat, max)), &mut scratch)
            .ok()?
            - base)
            .abs();
        weights.push(diff);
    }
    let largest = weights.iter().copied().fold(0., f64::max);
    if largest > 0. && largest.is_finite() {
        for ((_, max), impact) in axes.iter_mut().zip(weights) {
            *max /= 0.1 + 0.9 * impact / largest;
        }
    }
    Some(())
}

impl<'a> Families<'a> {
    /// A sparse forest is only worthwhile when many concrete builds
    /// reuse each input piece and each worker has substantial work.
    /// No arithmetic here participates in the proof of any bound.
    pub fn accepts(pools: &[Vec<&Piece>; 5], mode: &SetMode, threads: usize) -> bool {
        if !matches!(mode, SetMode::Any | SetMode::Selection(_)) {
            return false;
        }
        let mut fixed = true;
        for pool in pools {
            let Some(first) = pool.first() else {
                return false;
            };
            for p in pool {
                if !matches!(p.set,SetName::Known(k) if k<128) {
                    return false;
                }
                fixed &= p.set == first.set;
            }
        }
        let total: usize = pools.iter().map(Vec::len).product();
        total / pools.iter().map(Vec::len).sum::<usize>() >= 64
            && (fixed || total >= 8192 * threads.max(2))
    }

    pub fn new(
        pools: &[Vec<&'a Piece>; 5],
        mut features: Vec<Stat>,
        paired: Option<&super::objective::Objective>,
    ) -> Self {
        let keys = 1 + pools.iter().flatten().map(|p| key(p)).max().unwrap();
        features.sort_unstable_by_key(|&s| s as usize);
        features.dedup();
        let mut axes: Vec<_> = features
            .into_iter()
            .filter_map(|feature| {
                let max = pools
                    .iter()
                    .flatten()
                    .map(|p| contribution(p, feature).abs())
                    .fold(0., f64::max);
                (max > 0.).then_some((feature, max))
            })
            .collect();
        if let Some(obj) = paired {
            let _ = order_axes(obj, pools, &mut axes);
        }
        let total: usize = pools.iter().map(Vec::len).product();
        let mut plan = Self {
            nodes: Vec::new(),
            work: Vec::new(),
            cursor: AtomicUsize::new(0),
            keys,
            axes,
            chunk: (total / 512).max(4096),
        };
        let mut same = vec![[usize::MAX; 5]; keys];
        let mut wild = [0; 5];
        for (i, pool) in pools.iter().enumerate() {
            wild[i] = plan.cluster(&mut pool.clone(), true);
            let mut by_set = vec![Vec::new(); keys];
            for &item in pool {
                by_set[key(item)].push(item);
            }
            for (k, group) in by_set.iter_mut().enumerate() {
                if !group.is_empty() {
                    same[k][i] = plan.cluster(group, false);
                }
            }
        }
        // Choose the earlier repeated block first. This enumerates every
        // equality pattern exactly once, including 3+2 and four/five alike.
        for a in 1u8..=FULL {
            if a.count_ones() < 2 {
                continue;
            }
            for b in 0u8..=FULL {
                if b != 0
                    && (b & a != 0 || b.count_ones() < 2 || b.trailing_zeros() < a.trailing_zeros())
                {
                    continue;
                }
                for (ka, sa) in same.iter().enumerate() {
                    if (0..5).any(|i| a & (1 << i) != 0 && sa[i] == usize::MAX) {
                        continue;
                    }
                    for kb in 0..if b == 0 { 1 } else { keys } {
                        if b != 0
                            && (ka == kb
                                || (0..5).any(|i| b & (1 << i) != 0 && same[kb][i] == usize::MAX))
                        {
                            continue;
                        }
                        let roots = std::array::from_fn(|i| {
                            if a & (1 << i) != 0 {
                                sa[i]
                            } else if b & (1 << i) != 0 {
                                same[kb][i]
                            } else {
                                wild[i]
                            }
                        });
                        let blocked = (1u128 << ka) | if b == 0 { 0 } else { 1u128 << kb };
                        plan.push(roots, FULL ^ a ^ b, blocked);
                    }
                }
            }
        }
        plan.push(wild, FULL, 0);
        plan.work.sort_unstable_by_key(|f| {
            let a = f.free.count_ones();
            let b = f.blocked.count_ones();
            let order = if b == 1 && a < 2 { a } else { 2 + a };
            (order, f.size)
        });
        debug_assert_eq!(total, plan.work.iter().map(|f| f.size).sum::<usize>());
        plan
    }

    fn push(&mut self, roots: [usize; 5], free: u8, blocked: u128) {
        let size = self.count(roots, free, blocked);
        self.push_range(roots, free, blocked, size)
    }

    /// All singletons often account for most of a large inventory.
    /// Subdivide those disjoint ranges to keep the workers busy.
    fn push_range(&mut self, roots: [usize; 5], free: u8, blocked: u128, size: usize) {
        if size == 0 {
            return;
        }
        if size > self.chunk && free.count_ones() >= 3 {
            let mut split = None;
            let mut widest = -1.;
            for (slot, &id) in roots.iter().enumerate() {
                let node = &self.nodes[id];
                if let Some(children) = node.children {
                    if free & (1 << slot) != 0 && node.span > widest {
                        widest = node.span;
                        split = Some((slot, children));
                    }
                }
            }
            if let Some((slot, [a, b])) = split {
                let mut next = roots;
                next[slot] = a;
                let left = self.count(next, free, blocked);
                self.push_range(next, free, blocked, left);
                next[slot] = b;
                self.push_range(next, free, blocked, size - left);
                return;
            }
        }
        self.work.push(Family {
            roots,
            free,
            blocked,
            size,
        });
    }

    /// Reject a branch when a free slot has no possible unused set
    /// name. A singleton mask reserves its one remaining name. At a
    /// physical leaf these tests are both necessary and sufficient.
    pub fn split_slot(&self, family: &Family, roots: [usize; 5]) -> Step {
        let mut occupied = family.blocked;
        let mut split = None;
        let mut uniform = true;
        let mut widest = -1.;
        for (i, &id) in roots.iter().enumerate() {
            let node = &self.nodes[id];
            uniform &= node.uniform;
            if family.free & (1 << i) != 0 {
                let allowed = node.sets & !occupied;
                if allowed == 0 {
                    return Step::Empty;
                }
                if allowed.is_power_of_two() {
                    occupied |= allowed;
                }
            }
            if let Some(children) = node.children {
                if node.span > widest {
                    widest = node.span;
                    split = Some((i, children));
                }
            }
        }
        match split {
            Some((slot, children)) => Step::Split {
                slot,
                children,
                uniform,
            },
            None => Step::Leaf,
        }
    }

    pub fn next(&self) -> Option<Family> {
        self.work
            .get(self.cursor.fetch_add(1, Ordering::Relaxed))
            .copied()
    }

    /// Count injective assignments of the remaining slots to distinct
    /// set names. The descending mask pass uses a set at most once.
    pub fn count(&self, roots: [usize; 5], free: u8, blocked: u128) -> usize {
        let mut fixed = 1;
        let mut flexible = [0; 5];
        let mut k = 0;
        for (i, &id) in roots.iter().enumerate() {
            let node = &self.nodes[id];
            if free & (1 << i) == 0 {
                fixed *= node.size;
            } else {
                flexible[k] = id;
                k += 1;
            }
        }
        if k == 0 {
            return fixed;
        }
        if k == 1 {
            let node = &self.nodes[flexible[0]];
            let mut size = node.size;
            let mut bits = blocked;
            while bits != 0 {
                size -= node.hist[bits.trailing_zeros() as usize];
                bits &= bits - 1;
            }
            return fixed * size;
        }
        let mut dp = [0usize; 32];
        dp[0] = 1;
        let complete = (1usize << k) - 1;
        for set in 0..self.keys {
            if blocked & (1u128 << set) != 0 {
                continue;
            }
            for occupied in (0..complete).rev() {
                let prior = dp[occupied];
                if prior == 0 {
                    continue;
                }
                let mut bits = complete ^ occupied;
                while bits != 0 {
                    let i = bits.trailing_zeros() as usize;
                    dp[occupied | (1 << i)] += prior * self.nodes[flexible[i]].hist[set];
                    bits &= bits - 1;
                }
            }
        }
        fixed * dp[complete]
    }
}
#[cfg(test)]
mod tests;
