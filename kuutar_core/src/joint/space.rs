use super::{catalog::Catalog, JointRequest, TeamIds};
use crate::{search::filters::SetMode, Failure, Result};
use std::collections::HashMap;

mod neighborhood;
use neighborhood::Neighborhood;

type Position = (usize, usize);
type Pools = [[Vec<u64>; 5]; 4];

/// For one slot there are only 16 subsets of four recipients. A given
/// artifact contributes either to no recipient or to exactly one of them.
#[derive(Copy, Clone)]
struct Matches([u128; 16]);

impl Matches {
    fn empty() -> Self {
        let mut n = [0; 16];
        n[0] = 1;
        Self(n)
    }

    fn with(&mut self, allowed: u8) {
        for subset in (1..16).rev() {
            for r in 0..4 {
                let bit = 1 << r;
                if subset & bit != 0 && allowed & bit as u8 != 0 {
                    self.0[subset] += self.0[subset ^ bit];
                }
            }
        }
    }

    /// Invert the same recurrence in ascending subset order. Removing a
    /// selected piece excludes it from every other role's remaining pool.
    fn without(&mut self, allowed: u8) {
        for subset in 1..16 {
            for r in 0..4 {
                let bit = 1 << r;
                if subset & bit != 0 && allowed & bit as u8 != 0 {
                    self.0[subset] -= self.0[subset ^ bit];
                }
            }
        }
    }
}

pub(super) struct Space<'a> {
    request: &'a JointRequest,
    pools: Pools,
    preferred: Option<Pools>,
    order: [Position; 20],
    sets: HashMap<u64, ([u8; 4], &'a str)>,
    mask: [[u8; 5]; 4],
    allowed: HashMap<u64, u8>,
    counts: [Matches; 5],
    pub total: Option<usize>,
}

impl<'a> Space<'a> {
    pub fn new(request: &'a JointRequest, catalog: &Catalog<'a>) -> Result<Self> {
        let mut required = [[None; 5]; 4];
        let mut reserved = HashMap::new();
        let profiles = &request.team.profiles;
        let owners = profiles.each_ref().map(|p| p.character.name.as_str());
        for (r, rule) in request.roles.iter().enumerate() {
            let current = (0..5)
                .filter(|_| rule.lock_current)
                .filter_map(|k| request.current(r, k));
            for id in rule.locked_ids.iter().copied().chain(current) {
                let field = format!("roles[{r}].locked_ids");
                let piece = catalog.piece(id).map_err(|e| e.at(&field))?;
                let slot = piece.slot as usize;
                if required[r][slot].is_some_and(|other| other != id) {
                    return Err(Failure::new(
                        "input",
                        field,
                        format!("two locked pieces for {:?}", piece.slot),
                    ));
                }
                if reserved.insert(id, r).is_some_and(|previous| previous != r) {
                    return Err(Failure::new(
                        "input",
                        field,
                        format!("artifact {id} locked by two roles"),
                    ));
                }
                required[r][slot] = Some(id);
            }
        }
        let mut pools: Pools = Default::default();
        let mut preferred: Pools = Default::default();
        let mut highest = [[0; 5]; 4];
        let mut mask = [[0; 5]; 4];
        let mut sets = HashMap::new();
        let mut allowed = HashMap::new();
        let mut counts = [Matches::empty(); 5];
        for entry in catalog.entries {
            let a = &entry.artifact;
            if request.minimum_artifact_level.is_some_and(|n| a.level < n)
                || !request.filter.accepts_for(entry, &owners)
            {
                continue;
            }
            let slot = a.slot as usize;
            let bits = request
                .roles
                .each_ref()
                .map(|rule| rule.constraint.set_mode.mask(&a.set_name));
            let mut eligible = 0;
            for r in 0..4 {
                if reserved.get(&a.id).is_some_and(|&owner| owner != r)
                    || required[r][slot].is_some_and(|id| id != a.id)
                    || !request.roles[r].filter.accepts(entry, owners[r])
                {
                    continue;
                }
                pools[r][slot].push(a.id);
                if a.level > highest[r][slot] {
                    highest[r][slot] = a.level;
                    preferred[r][slot].clear();
                }
                if a.level == highest[r][slot] {
                    preferred[r][slot].push(a.id);
                }
                mask[r][slot] |= bits[r];
                eligible |= 1 << r;
            }
            sets.insert(a.id, (bits, a.set_name.as_str()));
            allowed.insert(a.id, eligible);
            counts[slot].with(eligible);
        }
        let mut order = std::array::from_fn(|i| (i / 5, i % 5));
        for &(r, slot) in &order {
            let current = request.current(r, slot);
            let pool = &mut pools[r][slot];
            if let Some(id) = required[r][slot] {
                if pool.is_empty() {
                    return Err(Failure::new(
                        "input",
                        format!("roles[{r}].locked_ids"),
                        format!("locked artifact {id} excluded by inventory filters"),
                    ));
                }
            }
            let by_id = |&id: &u64| (Some(id) != current, id);
            pool.sort_unstable_by_key(by_id);
            if preferred[r][slot].len() != pool.len() {
                preferred[r][slot].sort_unstable_by_key(by_id);
            } else {
                preferred[r][slot].clone_from(pool);
            }
        }
        order.sort_by_key(|&(r, k)| {
            (
                pools[r][k].len(),
                matches!(request.roles[r].constraint.set_mode, SetMode::Any),
                r,
                k,
            )
        });
        let total = if counts.iter().any(|ways| ways.0[15] == 0) {
            Some(0)
        } else {
            counts.iter().try_fold(1usize, |total, ways| {
                total.checked_mul(usize::try_from(ways.0[15]).ok()?)
            })
        };
        Ok(Self {
            request,
            preferred: (preferred != pools).then_some(preferred),
            pools,
            mask,
            sets,
            order,
            allowed,
            counts,
            total,
        })
    }

    fn completions(&self, ids: &TeamIds, depth: usize) -> usize {
        let mut ways = self.counts;
        let mut need = [15; 5];
        for &(r, k) in &self.order[..depth] {
            need[k] &= !(1 << r);
            ways[k].without(self.allowed[&ids[r][k]]);
        }
        (0..5).map(|k| ways[k].0[need[k]] as usize).product()
    }

    fn reachable(&self, ids: &TeamIds, depth: usize, role: usize) -> bool {
        let mode = &self.request.roles[role].constraint.set_mode;
        if matches!(mode, SetMode::Any) {
            return true;
        }
        if let SetMode::Selection(selection) = mode {
            let mut names = [""; 5];
            let mut used = 0;
            for &(r, k) in &self.order[..depth] {
                if r == role {
                    names[used] = self.sets[&ids[r][k]].1;
                    used += 1;
                }
            }
            return selection.reachable(names[..used].iter().copied(), 5 - used);
        }
        let mut masks = self.mask[role];
        for &(r, k) in &self.order[..depth] {
            if r == role {
                masks[k] = self.sets[&ids[r][k]].0[role];
            }
        }
        mode.reachable(masks)
    }
}

/// The exact cursor stores one partial assignment. A limited search also
/// remembers its local moves so it can skip them during exact traversal.
pub(super) struct Cursor<'a> {
    space: &'a Space<'a>,
    chosen: TeamIds,
    depth: usize,
    offset: [usize; 20],
    pub exhausted: bool,
    pub pruned: usize,
    pub pruned_nodes: usize,
    neighborhood: Option<Neighborhood>,
}

impl<'a> Cursor<'a> {
    pub fn new(space: &'a Space<'a>) -> Self {
        let impossible = (0..4).any(|r| {
            !space.request.roles[r]
                .constraint
                .set_mode
                .reachable(space.mask[r])
        });
        Self {
            space,
            chosen: [[0; 5]; 4],
            depth: 0,
            offset: [0; 20],
            exhausted: space.total == Some(0) || impossible,
            pruned: if impossible {
                space.total.unwrap_or(0)
            } else {
                0
            },
            pruned_nodes: usize::from(impossible),
            neighborhood: None,
        }
    }

    pub fn seeking_feasible(&self) -> bool {
        self.neighborhood.as_ref().is_some_and(Neighborhood::seeking_feasible)
    }

    pub fn rejected(&mut self, ids: TeamIds, penalty: f64) {
        if let Some(local) = &mut self.neighborhood {
            local.rejected(ids, penalty);
        }
    }

    pub fn scored(&mut self, ids: &TeamIds, value: f64) {
        if let Some(local) = &mut self.neighborhood {
            local.scored(ids, value);
        }
    }

    /// A sweep can pause the cursor, but only exact traversal can exhaust it.
    pub fn advance(&mut self, stop: impl Fn() -> bool) -> bool {
        let Some(local) = self.neighborhood.as_mut().filter(|n| n.active()) else {
            return false;
        };
        local.advance(self.space, stop);
        true
    }

    pub fn next(&mut self, stop: impl Fn() -> bool) -> Option<TeamIds> {
        let s = self.space;
        if let Some(local) = self.neighborhood.as_mut().filter(|n| n.active()) {
            return local.next(s, &stop);
        }
        while !self.exhausted && !stop() {
            let d = self.depth;
            let (r, k) = s.order[d];
            let pool = &s.pools[r][k];
            let Some(&id) = pool.get(self.offset[d]) else {
                self.offset[d] = 0;
                if d == 0 {
                    self.exhausted = true;
                } else {
                    self.depth -= 1;
                }
                continue;
            };
            self.offset[d] += 1;
            if s.order[..d]
                .iter()
                .any(|&(other, slot)| slot == k && self.chosen[other][slot] == id)
            {
                continue;
            }
            self.chosen[r][k] = id;
            if !s.reachable(&self.chosen, d + 1, r) {
                self.pruned_nodes += 1;
                if s.total.is_some() {
                    self.pruned += s.completions(&self.chosen, d + 1);
                }
                continue;
            }
            if d + 1 == 20 {
                if let Some(local) = &mut self.neighborhood {
                    if local.visited.remove(&self.chosen).is_some() {
                        continue;
                    }
                } else if s.request.time_limit_ms.is_some()
                    || s.request
                        .max_evaluations
                        .is_some_and(|n| s.total.is_none_or(|total| n < total))
                {
                    self.neighborhood = Some(Neighborhood::new(s, self.chosen));
                }
                return Some(self.chosen);
            }
            self.depth += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subset_counts_and_removing_a_reserved_piece_match_explicit_assignments() {
        fn enumerate(items: &[u8], roles: u8, used: u8) -> u128 {
            if roles == 0 {
                return 1;
            }
            let role = 1 << roles.trailing_zeros();
            items
                .iter()
                .enumerate()
                .filter(|&(i, mask)| mask & role != 0 && used & (1 << i) == 0)
                .map(|(i, _)| enumerate(items, roles ^ role, used | (1 << i)))
                .sum()
        }
        let mut items = vec![0b0011, 0b0110, 0b1001, 0b1110, 0b0101, 0b1111];
        let mut counts = Matches::empty();
        for &item in &items {
            counts.with(item);
        }
        loop {
            for roles in 0..16 {
                assert_eq!(counts.0[roles], enumerate(&items, roles as u8, 0));
            }
            let Some(item) = items.pop() else {
                break;
            };
            counts.without(item);
        }
    }
}
