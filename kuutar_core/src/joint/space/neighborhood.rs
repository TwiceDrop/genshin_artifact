use super::{Pools, Space, TeamIds};
use std::collections::{hash_map::Entry, BTreeMap, HashMap, VecDeque};

type Picks = [Option<(f64, u64)>; 5];

enum Stage {
    Pieces,
    Builds,
    Teams,
    Improve,
    Pairs,
    Exact,
}

/// Each move is scored as a complete team. The first sweep compares
/// individual substitutions and swaps against a common starting point.
pub(super) struct Neighborhood {
    base: TeamIds,
    focused: bool,
    cursor: usize,
    count: usize,
    rounds_left: usize,
    stage: Stage,
    builds: [Option<(f64, [u64; 5])>; 4],
    closest: Option<(f64, TeamIds)>,
    columns: [Option<(f64, [u64; 4])>; 5],
    best: Option<(f64, TeamIds)>,
    proposals: VecDeque<TeamIds>,
    pub(super) visited: HashMap<TeamIds, Option<f64>>,
}

fn keep<T: Ord>(pick: &mut Option<(f64, T)>, value: f64, item: T) {
    if pick
        .as_ref()
        .is_none_or(|(v, old)| value > *v || (value == *v && &item < old))
    {
        *pick = Some((value, item));
    }
}

fn sweep_size(pools: &Pools) -> usize {
    20 * pools.iter().flatten().map(Vec::len).max().unwrap()
}

impl Neighborhood {
    pub(super) fn new(space: &Space<'_>, base: TeamIds) -> Self {
        let initial = space.preferred.as_ref().unwrap_or(&space.pools);
        Self {
            base,
            cursor: 0,
            count: sweep_size(initial),
            focused: space.preferred.is_some(),
            // At most one sweep per equipped position keeps the visited
            // set linear in inventory size, even for an unlimited timer.
            rounds_left: 20,
            visited: HashMap::from([(base, None)]),
            stage: Stage::Pieces,
            builds: [None; 4],
            closest: None,
            columns: [None; 5],
            best: None,
            proposals: VecDeque::new(),
        }
    }

    fn pools<'s>(&self, s: &'s Space<'_>) -> &'s Pools {
        if self.focused {
            s.preferred.as_ref().unwrap()
        } else {
            &s.pools
        }
    }

    pub(super) fn active(&self) -> bool {
        !matches!(self.stage, Stage::Exact)
    }

    pub(super) fn seeking_feasible(&self) -> bool {
        self.active() && self.best.is_none()
    }

    pub(super) fn rejected(&mut self, ids: TeamIds, penalty: f64) {
        keep(&mut self.closest, -penalty, ids);
        if matches!(self.stage, Stage::Pieces) {
            for (slot, pick) in self.columns.iter_mut().enumerate() {
                if ids == self.base || (0..4).any(|r| ids[r][slot] != self.base[r][slot]) {
                    keep(pick, -penalty, ids.map(|row| row[slot]));
                }
            }
        }
    }

    pub(super) fn scored(&mut self, ids: &TeamIds, value: f64) {
        if !self.active() {
            return;
        }
        *self.visited.get_mut(ids).expect("issued joint move") = Some(value);
        keep(&mut self.best, value, *ids);
        if !matches!(self.stage, Stage::Pieces | Stage::Builds) {
            return;
        }
        let mut changed = 0u8;
        for (r, row) in ids.iter().enumerate() {
            if row != &self.base[r] {
                changed |= 1 << r;
            }
        }
        if changed.count_ones() == 1 {
            let r = changed.trailing_zeros() as usize;
            keep(&mut self.builds[r], value, ids[r]);
        }
    }

    pub(super) fn advance(&mut self, s: &Space<'_>, stop: impl Fn() -> bool) {
        match self.stage {
            Stage::Pieces => {
                // A column contains the entire swap, including the donor.
                // Combine independent slots and recheck sets before scoring.
                if self.best.is_none() {
                    let mut ids = self.base;
                    for (slot, pick) in self.columns.iter().enumerate() {
                        if let Some((_, column)) = pick {
                            for r in 0..4 {
                                ids[r][slot] = column[r];
                            }
                        }
                    }
                    if (0..4).all(|r| s.reachable(&ids, 20, r)) {
                        self.proposals.push_back(ids);
                    }
                }
                self.build_moves(s, stop);
                self.stage = Stage::Builds;
            }
            Stage::Builds => {
                self.team_moves();
                self.stage = Stage::Teams;
            }
            Stage::Teams | Stage::Improve | Stage::Pairs => {
                if let Some((_, ids)) = self
                    .best
                    .or(self.closest)
                    .filter(|(_, ids)| ids != &self.base && self.rounds_left > 0)
                {
                    self.rounds_left -= 1;
                    self.base = ids;
                    self.cursor = 0;
                    self.stage = Stage::Improve;
                } else if !matches!(self.stage, Stage::Pairs) && self.best.is_some() {
                    self.pair_moves(s, stop);
                    self.stage = Stage::Pairs;
                } else if self.focused {
                    // Start with the highest level available to each role and
                    // slot. Re-open the entire legal inventory before exact DFS.
                    self.focused = false;
                    self.cursor = 0;
                    self.count = sweep_size(&s.pools);
                    self.builds = [None; 4];
                    self.columns = [None; 5];
                    self.stage = Stage::Pieces;
                } else {
                    self.stage = Stage::Exact;
                }
            }
            Stage::Exact => unreachable!(),
        }
    }

    /// Keep one measured representative per slot, both overall and within
    /// each set. A losing replacement can be part of a winning four-piece.
    fn build_moves(&mut self, s: &Space<'_>, stop: impl Fn() -> bool) {
        let mut sets = BTreeMap::new();
        let mut best: [Picks; 4] = [[None; 5]; 4];
        for entry in &s.request.inventory {
            if stop() {
                return;
            }
            let piece = &entry.artifact;
            let Some(&allowed) = s.allowed.get(&piece.id) else {
                continue;
            };
            let slot = piece.slot as usize;
            for (r, slots) in best.iter_mut().enumerate() {
                if allowed & (1 << r) == 0 {
                    continue;
                }
                let mut ids = self.base;
                exchange(&mut ids, r, slot, piece.id);
                let Some(&Some(value)) = self.visited.get(&ids) else {
                    continue;
                };
                keep(&mut slots[slot], value, piece.id);
                let group = sets.entry((&piece.set_name, r)).or_insert([None; 5]);
                keep(&mut group[slot], value, piece.id);
            }
        }
        for (r, slots) in best.iter().enumerate() {
            for mask in 1u8..32 {
                if mask.count_ones() >= 2 {
                    self.bundle(s, r, slots, mask);
                }
            }
        }
        for ((_, r), slots) in sets {
            if stop() {
                return;
            }
            for off in 0..5 {
                // Moving the off-set slot may require changing two pieces
                // together to keep the four-piece bonus.
                let mut whole = slots;
                whole[off] = best[r][off];
                self.bundle(s, r, &whole, 31);
                self.bundle(s, r, &slots, 31 ^ (1 << off));
            }
        }
    }

    fn bundle(&mut self, s: &Space<'_>, role: usize, slots: &Picks, mask: u8) {
        let mut ids = self.base;
        for (k, &slot) in slots.iter().enumerate() {
            if mask & (1 << k) != 0 {
                let Some((_, id)) = slot else { return };
                exchange(&mut ids, role, k, id);
            }
        }
        // Each column is an already legal swap. Check the final sets of
        // everyone involved, including teammates who gave up a piece.
        if (0..4).all(|r| s.reachable(&ids, 20, r)) {
            self.proposals.push_back(ids);
        }
    }

    fn team_moves(&mut self) {
        // Try every subset of the best individual builds. Two independent
        // upgrades can need the same spare item, or interact through buffs.
        'subset: for mask in 1u8..16 {
            if mask.count_ones() < 2 {
                continue;
            }
            let mut ids = self.base;
            for r in 0..4 {
                if mask & (1 << r) != 0 {
                    let Some((_, build)) = self.builds[r] else {
                        continue 'subset;
                    };
                    ids[r] = build;
                }
                if ids[..r]
                    .iter()
                    .any(|row| (0..5).any(|k| row[k] == ids[r][k]))
                {
                    continue 'subset;
                }
            }
            self.proposals.push_back(ids);
        }
    }

    /// When no single move improves the best team, try two spare pieces
    /// together. Rank by actual single substitutions against this centre,
    /// including those visited in earlier rounds. Four roles times ten
    /// slot pairs should cost at most one more single sweep.
    fn pair_moves(&mut self, s: &Space<'_>, stop: impl Fn() -> bool) {
        let width = (self.count / (4 * 10)).isqrt();
        let mut spares = Vec::new();
        for r in 0..4 {
            let mut picks: [Vec<_>; 5] = std::array::from_fn(|_| Vec::new());
            for (k, items) in picks.iter_mut().enumerate() {
                for &id in &self.pools(s)[r][k] {
                    if stop() {
                        return;
                    }
                    if self.base.iter().any(|row| row[k] == id) {
                        continue;
                    }
                    let mut ids = self.base;
                    ids[r][k] = id;
                    if let Some(&Some(value)) = self.visited.get(&ids) {
                        items.push((value, id));
                    }
                }
                let order =
                    |a: &(f64, u64), b: &(f64, u64)| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1));
                if items.len() > width {
                    items.select_nth_unstable_by(width, order);
                    items.truncate(width);
                }
                items.sort_unstable_by(order);
                spares.extend(items.iter().map(|&(value, id)| (value, (id, r, k))));
            }
            for k in 0..5 {
                for j in 0..k {
                    for &(_, a) in &picks[k] {
                        for &(_, b) in &picks[j] {
                            if stop() {
                                return;
                            }
                            let mut ids = self.base;
                            ids[r][k] = a;
                            ids[r][j] = b;
                            if s.reachable(&ids, 20, r) {
                                self.proposals.push_back(ids);
                            }
                        }
                    }
                }
            }
        }

        // Also combine promising spare pieces on different characters.
        // The square-root cutoff bounds this by half a single sweep.
        spares.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        spares.truncate(self.count.isqrt());
        for (i, &(_, (a, r, k))) in spares.iter().enumerate() {
            for &(_, (b, t, j)) in &spares[..i] {
                if stop() {
                    return;
                }
                if r != t && a != b {
                    let mut ids = self.base;
                    ids[r][k] = a;
                    ids[t][j] = b;
                    self.proposals.push_back(ids);
                }
            }
        }
    }

    fn issue(&mut self, ids: TeamIds) -> bool {
        if let Entry::Vacant(entry) = self.visited.entry(ids) {
            entry.insert(None);
            return true;
        }
        false
    }

    pub(super) fn next(&mut self, s: &Space<'_>, stop: impl Fn() -> bool) -> Option<TeamIds> {
        while !stop() {
            if let Some(ids) = self.proposals.pop_front() {
                if self.issue(ids) {
                    return Some(ids);
                }
                continue;
            }
            if self.cursor == self.count {
                return None;
            }
            let i = self.cursor;
            self.cursor += 1;
            let (r, k) = (i % 4, (i / 4) % 5);
            let Some(&id) = self.pools(s)[r][k].get(i / 20) else {
                continue;
            };
            let old = self.base[r][k];
            if id == old {
                continue;
            }
            let mut ids = self.base;
            if let Some(other) = exchange(&mut ids, r, k, id) {
                if s.allowed[&old] & (1 << other) == 0 || !s.reachable(&ids, 20, other) {
                    continue;
                }
            }
            if s.reachable(&ids, 20, r) && self.issue(ids) {
                return Some(ids);
            }
        }
        None
    }
}

/// An occupied piece may only be taken together with the reverse swap.
fn exchange(ids: &mut TeamIds, role: usize, slot: usize, id: u64) -> Option<usize> {
    let owner = ids.iter().position(|b| b[slot] == id);
    if let Some(other) = owner {
        ids[other][slot] = ids[role][slot];
    }
    ids[role][slot] = id;
    owner
}
