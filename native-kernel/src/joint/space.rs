use super::{catalog::Catalog, JointRequest, TeamIds};
use crate::{search::filters::SetMode, Failure, Result};
use std::collections::{HashMap, HashSet};

type Position = (usize, usize);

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
    pools: [[Vec<u64>; 5]; 4],
    order: [Position; 20],
    sets: HashMap<u64, [u8; 4]>,
    mask: [[u8; 5]; 4],
    allowed: HashMap<u64, u8>,
    counts: [Matches; 5],
    pub total: Option<usize>,
}

impl<'a> Space<'a> {
    pub fn new(request: &'a JointRequest, catalog: &Catalog<'_>) -> Result<Self> {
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
        let mut pools: [[Vec<u64>; 5]; 4] =
            std::array::from_fn(|_| std::array::from_fn(|_| Vec::new()));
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
                mask[r][slot] |= bits[r];
                eligible |= 1 << r;
            }
            sets.insert(a.id, bits);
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
            pool.sort_unstable_by_key(|&id| (Some(id) != current, id));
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
        let mut masks = self.mask[role];
        for &(r, k) in &self.order[..depth] {
            if r == role {
                masks[k] = self.sets[&ids[r][k]][role];
            }
        }
        mode.reachable(masks)
    }
}

/// A cursor stores only the current partial assignment. No list of the
/// potentially enormous Cartesian product is ever materialized.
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

    pub fn next(&mut self, stop: impl Fn() -> bool) -> Option<TeamIds> {
        let s = self.space;
        if let Some(local) = &mut self.neighborhood {
            if let Some(ids) = local.next(s, &stop) {
                return Some(ids);
            }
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
                    if local.visited.remove(&self.chosen) {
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

/// A small budget should reach all four roles before spending it on many
/// variants of the last few slots. Try individual substitutions and legal
/// exchanges around the first build, then continue the exact traversal.
/// Only neighbors need a seen set, bounded by four times the inventory.
struct Neighborhood {
    base: TeamIds,
    cursor: usize,
    count: usize,
    visited: HashSet<TeamIds>,
}

impl Neighborhood {
    fn new(space: &Space<'_>, base: TeamIds) -> Self {
        let width = space.pools.iter().flatten().map(Vec::len).max().unwrap();
        Self {
            base,
            cursor: 0,
            count: 20 * width,
            visited: HashSet::new(),
        }
    }

    fn next(&mut self, s: &Space<'_>, stop: impl Fn() -> bool) -> Option<TeamIds> {
        while self.cursor < self.count && !stop() {
            let i = self.cursor;
            self.cursor += 1;
            let (r, k) = (i % 4, (i / 4) % 5);
            let Some(&id) = s.pools[r][k].get(i / 20) else {
                continue;
            };
            let old = self.base[r][k];
            if id == old {
                continue;
            }
            let mut ids = self.base;
            ids[r][k] = id;
            if let Some(other) = self.base.iter().position(|build| build[k] == id) {
                if s.allowed[&old] & (1 << other) == 0 {
                    continue;
                }
                ids[other][k] = old;
                if !s.reachable(&ids, 20, other) {
                    continue;
                }
            }
            if s.reachable(&ids, 20, r) && self.visited.insert(ids) {
                return Some(ids);
            }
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
