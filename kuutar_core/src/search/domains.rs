use super::filters::SetMode;
use crate::panel::{Piece, Stat};
use std::collections::HashMap;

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

/// Preserve each attribute's addition order, including repeated rolls.
/// A missing roll contributes zero. Between the two endpoints every
/// addition is monotone even at floating-point comparison boundaries.
fn endpoints(items: &[&Piece]) -> [Piece; 2] {
    let mut ranges = HashMap::<(usize, Stat), (f64, f64, usize)>::new();
    for item in items {
        for (index, &(key, value)) in item.rolls.iter().enumerate() {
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

impl<'a> Layout<'a> {
    pub fn new(
        mut pools: [Vec<&'a Piece>; 5],
        mode: &SetMode,
        grouped: bool,
        bounds: bool,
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
            pool.sort_unstable_by(|a, b| a.set.cmp(&b.set).then(a.id.cmp(&b.id)));
            pool.chunk_by(|a, b| a.set == b.set)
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

/// Assign disjoint ranges of the widest slot, maintaining canonical slot
/// order when computing each panel and when breaking ties between scores.
pub(super) fn partitions<'a>(
    pools: [Vec<&'a Piece>; 5],
    threads: usize,
    mode: &SetMode,
    grouped: bool,
    bounds: bool,
) -> Vec<Layout<'a>> {
    let slot = (0..5).max_by_key(|&i| pools[i].len()).unwrap();
    let width = pools[slot].len();
    let workers = threads.min(width.max(1));
    (0..workers)
        .map(|n| {
            let local = std::array::from_fn(|i| {
                if i == slot {
                    pools[i][n * width / workers..(n + 1) * width / workers].to_vec()
                } else {
                    pools[i].clone()
                }
            });
            Layout::new(local, mode, grouped, bounds)
        })
        .collect()
}
