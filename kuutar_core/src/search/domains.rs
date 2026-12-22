use super::{
    family::Families,
    objective::Rank,
    filters::{Constraints, Direction, Metric, PanelGoal, SetMode},
};
use crate::panel::{Piece, Stat};
use std::{
    collections::HashMap,
    ops::Range,
    sync::atomic::{AtomicUsize, Ordering},
};

/// Scheduling only. Count builds surviving the set requirement, before
/// stat or rank pruning. Each slot has at most three distinct masks, even
/// for a repeated 2+2 requirement. The full product still drives progress.
pub(super) fn feasible_count(pools: &[Vec<&Piece>; 5], mode: &SetMode) -> usize {
    fn count(mode: &SetMode, counts: &[[usize; 4]; 5], mut masks: [u8; 5], depth: usize) -> usize {
        if depth == masks.len() {
            return usize::from(mode.reachable(masks));
        }
        let mut total = 0;
        for (mask, &width) in counts[depth].iter().enumerate() {
            if width != 0 {
                masks[depth] = mask as u8;
                total += width * count(mode, counts, masks, depth + 1);
            }
        }
        total
    }

    let counts = pools.each_ref().map(|pool| {
        let mut widths = [0; 4];
        // An omitted slot contributes one choice without set membership.
        widths[0] = usize::from(pool.is_empty());
        for item in pool {
            widths[mode.mask(&item.set) as usize] += 1;
        }
        widths
    });
    count(mode, &counts, [0; 5], 0)
}

/// A domain contains alternatives for one slot. Bounds are only evaluated
/// after the occupied slots' set names are fixed in their exact order.
pub(super) struct Domain<'a> {
    pub pieces: Vec<&'a Piece>,
    pub mask: u8,
    ends: Option<[Piece; 2]>,
}

impl<'a> Domain<'a> {
    fn new(items: &[&'a Piece], mode: &SetMode, bounds: bool) -> Self {
        let ends = (bounds && items.len() > 1).then(|| endpoints(items));
        Self {
            pieces: items.to_vec(),
            mask: mode.mask(&items[0].set),
            ends,
        }
    }

    pub fn endpoint(&self, high: bool) -> &Piece {
        match &self.ends {
            Some(ends) => &ends[usize::from(high)],
            None => self.pieces[0],
        }
    }
}

/// Synthetic endpoints may combine rolls from different pieces. Reserve
/// multiplication headroom before using these bounds. Beyond it, score
/// real equipment directly so only genuine overflows become input errors.
pub(super) fn bounded_rolls(pieces: &[Piece]) -> bool {
    let magnitude: f64 = pieces
        .iter()
        .flat_map(|piece| &piece.rolls)
        .map(|(_, value)| value.abs())
        .sum();
    magnitude <= f64::MAX.sqrt()
}

/// Index each attribute independently, just like RollTotals. Contributions
/// of the same kind can occupy different main/substat positions on different
/// pieces. A position in this envelope is the ordinal of that attribute.
/// A missing roll contributes zero. Between the two endpoints every
/// addition is monotone even at floating-point comparison boundaries.
pub(super) fn endpoints(items: &[&Piece]) -> [Piece; 2] {
    let mut ranges = HashMap::<(usize, Stat), (f64, f64, usize)>::new();
    for item in items {
        let mut ordinal = [0usize; Stat::PhysicalBonus as usize + 1];
        for &(key, value) in &item.rolls {
            let index = ordinal[key as usize];
            ordinal[key as usize] += 1;
            let (lo, hi, n) = ranges.entry((index, key)).or_insert((value, value, 0));
            *lo = lo.min(value);
            *hi = hi.max(value);
            *n += 1;
        }
    }
    let mut ranges: Vec<_> = ranges.into_iter().collect();
    ranges.sort_unstable_by_key(|((index, key), _)| (*index, *key as usize));
    let mut lo = items[0].clone();
    lo.rolls.clear();
    let mut hi = lo.clone();
    for ((_, key), (low, high, n)) in ranges {
        lo.rolls
            .push((key, if n == items.len() { low } else { low.min(0.) }));
        hi.rolls
            .push((key, if n == items.len() { high } else { high.max(0.) }));
    }
    [lo, hi]
}

pub(super) struct Layout<'a> {
    pub domains: [Vec<Domain<'a>>; 5],
    pub masks: [u8; 5],
    pub widths: [usize; 5],
}

/// Each slot's roll envelope includes all its sets. With five slots, every
/// active set pattern is represented by two ordered pairs: distinct names
/// for 2+2, equal names for four pieces, and Empty for each unused pair.
/// Singletons give no effect. We include both application orders, even for
/// unreachable pairings. An unknown set or a failing synthetic endpoint
/// leaves the original traversal responsible for reporting real errors.
pub(super) fn certify_rank(
    rank: Rank<'_>,
    pools: &[Vec<&Piece>; 5],
    total: usize,
    mode: &SetMode,
    threads: usize,
) -> bool {
    use crate::equipment::SetName;
    let mut names = std::collections::HashSet::new();
    names.insert(SetName::Empty);
    let mut average = total;
    for pool in pools {
        if pool.is_empty() {
            return false;
        }
        let mut domains = std::collections::HashSet::new();
        for &piece in pool {
            if matches!(piece.set, SetName::Unknown(_)) {
                return false;
            }
            names.insert(piece.set.clone());
            domains.insert((&piece.set, main_class(piece)));
        }
        average /= domains.len();
    }
    // Small scattered set groups cost more to bound than to enumerate.
    // A family can instead cover many distinct singleton choices at once.
    if average < 16 && !Families::accepts(pools, mode, threads) {
        return false;
    }
    // Preflight before any reordering. A non-finite high score, including
    // any intermediate node, disqualifies the entire plan from rank pruning.
    let mut rolls = pools.each_ref().map(|pool| endpoints(pool));
    let mut scratch = crate::dsl::Scratch::default();
    for a in &names {
        for b in &names {
            for (pair, name) in rolls.iter_mut().zip([a, a, b, b, &SetName::Empty]) {
                for piece in pair {
                    piece.set = name.clone();
                }
            }
            let low = rolls.each_ref().map(|p| &p[0]);
            let high = rolls.each_ref().map(|p| &p[1]);
            if !rank.certified(&low, &high, &mut scratch) {
                return false;
            }
        }
    }
    true
}

// Keep CR and CD circlets in separate domains so the same main roll
// cannot supply both maxima. Other slots retain their set-only grouping.
fn main_class(piece: &Piece) -> usize {
    if piece.slot == crate::input::Slot::Head {
        piece.rolls[0].0 as usize
    } else {
        0
    }
}

impl<'a> Layout<'a> {
    /// Visit groups with promising rolls earlier. These keys never
    /// determine eligibility, bounds or scores; actual panels do.
    fn prioritize(&mut self, goal: &PanelGoal) {
        let primary = match goal.metric {
            Metric::Hp => Stat::HPPercentage,
            Metric::Atk => Stat::ATKPercentage,
            Metric::Def => Stat::DEFPercentage,
            Metric::ElementalMastery => Stat::ElementalMastery,
            Metric::Recharge => Stat::Recharge,
            Metric::Critical => Stat::CriticalRate,
            Metric::CriticalDamage => Stat::CriticalDamage,
        };
        let high = matches!(goal.direction, Direction::Desc);
        let priority = |d: &Domain| {
            let value: f64 = d
                .endpoint(high)
                .rolls
                .iter()
                .filter(|(k, _)| *k == primary)
                .map(|(_, v)| *v)
                .sum();
            if high {
                -value
            } else {
                value
            }
        };
        for domains in &mut self.domains {
            domains.sort_unstable_by(|a, b| {
                priority(a)
                    .total_cmp(&priority(b))
                    .then(a.pieces[0].id.cmp(&b.pieces[0].id))
            });
        }
    }

    pub fn new(
        mut pools: [Vec<&'a Piece>; 5],
        mode: &SetMode,
        grouped: bool,
        bounds: bool,
        damage: bool,
    ) -> Self {
        // A missing slot has one way to leave it empty and no set bits.
        let widths = std::array::from_fn(|i| pools[i].len().max(1));
        let domains = pools.each_mut().map(|pool| {
            if pool.is_empty() {
                return Vec::new();
            }
            if !grouped {
                return vec![Domain::new(pool, mode, false)];
            }
            if !bounds && !matches!(mode, SetMode::Selection(_)) {
                // Only membership in the requested sets matters to reachability.
                // Every concrete build still applies its own equipment effects.
                let mask = |item: &Piece| mode.mask(&item.set);
                pool.sort_unstable_by_key(|item| (mask(item), item.id));
                return pool
                    .chunk_by(|a, b| mask(a) == mask(b))
                    .map(|group| Domain::new(group, mode, false))
                    .collect();
            }
            let key = |piece: &Piece| if damage { main_class(piece) } else { 0 };
            pool.sort_unstable_by(|a, b| {
                a.set
                    .cmp(&b.set)
                    .then(key(a).cmp(&key(b)))
                    .then(a.id.cmp(&b.id))
            });
            pool.chunk_by(|a, b| a.set == b.set && key(a) == key(b))
                .map(|group| Domain::new(group, mode, bounds))
                .collect()
        });
        let masks = domains
            .each_ref()
            .map(|groups| groups.iter().fold(0, |bits, g| bits | g.mask));
        Self {
            domains,
            masks,
            widths,
        }
    }
}

pub(super) enum Partitions<'a> {
    Tree(Vec<Layout<'a>>),
    Families(Layout<'a>, Families<'a>, usize),
    Dense(Layout<'a>, Blocks),
    Groups(Layout<'a>, Blocks, usize),
}

impl Partitions<'_> {
    pub fn workers(&self) -> usize {
        match self {
            Self::Tree(layouts) => layouts.len(),
            Self::Families(_, _, workers) => *workers,
            Self::Dense(_, blocks) | Self::Groups(_, blocks, _) => blocks.workers,
        }
    }
}

/// Claim disjoint runs of builds. Relaxed ordering suffices because the
/// cursor allocates indices; it never publishes mutable candidate data.
pub(super) struct Blocks {
    workers: usize,
    next: AtomicUsize,
    total: usize,
    size: usize,
}

impl Blocks {
    fn new(workers: usize, total: usize) -> Self {
        // Bound synchronization to a handful of claims per worker.
        let size = if workers == 1 {
            total
        } else {
            total.div_ceil(workers * 16)
        };
        Self {
            workers,
            total,
            size,
            next: AtomicUsize::new(0),
        }
    }
    pub fn take(&self) -> Option<Range<usize>> {
        let end = |i: usize| i.saturating_add(self.size).min(self.total);
        let start = self
            .next
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |i| {
                (i < self.total).then(|| end(i))
            })
            .ok()?;
        Some(start..end(start))
    }
}

pub(super) fn partitions<'a>(
    mut pools: [Vec<&'a Piece>; 5],
    threads: usize,
    constraint: &Constraints,
    grouped: bool,
    bounds: bool,
    dense: Option<usize>,
    panel: Option<&PanelGoal>,
    rank: Option<Rank<'_>>,
) -> Partitions<'a> {
    let mode = &constraint.set_mode;
    let damage = rank.is_some();
    let slot = (0..5).max_by_key(|&i| pools[i].len()).unwrap();
    let workers = threads.min(pools[slot].len().max(1));
    if let Some(total) = dense {
        return Partitions::Dense(
            Layout::new(pools, mode, false, false, false),
            Blocks::new(workers, total),
        );
    }
    if let Some(plan) = rank.filter(|_| Families::accepts(&pools, mode, threads)) {
        let mut features = plan.features();
        constraint.split_features(&mut features);
        let paired = match plan {
            Rank::Interval(obj @ super::objective::Objective::Dsl(p)) if p.has_catalysis_pairs() => Some(obj),
            _ => None,
        };
        let families = Families::new(&pools, features, paired);
        return Partitions::Families(
            Layout::new(pools, mode, false, false, false),
            families,
            workers,
        );
    }
    let build = |pools| {
        let mut layout = Layout::new(pools, mode, grouped, bounds, damage);
        if let Some(goal) = panel {
            layout.prioritize(goal);
        }
        layout
    };
    if workers > 1 && (panel.is_some() || damage) {
        // Share one bounded layout when enough independent set prefixes exist.
        // Other searches retain the widest-slot split and its tighter bounds.
        let layout = build(pools.clone());
        let mut depth = 0;
        let mut total = 1;
        while depth < 5 && total < workers * 8 {
            total *= layout.domains[depth].len().max(1);
            depth += 1;
        }
        if total >= workers * 4 {
            return Partitions::Groups(layout, Blocks::new(workers, total), depth);
        }
    }
    // Split the widest slot for group pruning and the exhaustive reference.
    let width = pools[slot].len();
    // Spread required-set pieces across workers, including sorted inventories.
    let balance = workers > 1 && grouped && !bounds;
    if balance {
        pools[slot].sort_unstable_by_key(|item| mode.mask(&item.set));
    }
    Partitions::Tree(
        (0..workers)
            .map(|n| {
                let local = std::array::from_fn(|i| {
                    if i == slot && balance {
                        pools[i].iter().skip(n).step_by(workers).copied().collect()
                    } else if i == slot {
                        pools[i][n * width / workers..(n + 1) * width / workers].to_vec()
                    } else {
                        pools[i].clone()
                    }
                });
                build(local)
            })
            .collect(),
    )
}
