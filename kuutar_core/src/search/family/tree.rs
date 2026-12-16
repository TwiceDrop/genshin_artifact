//! One slot's binary tree. A free slot may use any remaining singleton
//! name. Fixed slots have one tree per actual set.
use super::super::domains::endpoints;
use super::{contribution, key, Families, Node, Piece, SetName};

impl<'a> Families<'a> {
    /// Split where the weighted sum of the two children's optimistic
    /// extrema falls furthest. Sorting and normalization only guide work
    /// order. The exact ordinal endpoints below determine all pruning.
    fn split(&self, items: &mut [&'a Piece]) -> (usize, f64) {
        let n = items.len();
        let dims = self.axes.len();
        let mut order: Vec<_> = items
            .iter()
            .copied()
            .map(|piece| {
                let values: Vec<_> = self
                    .axes
                    .iter()
                    .map(|&(stat, max)| contribution(piece, stat) / max)
                    .collect();
                (piece, values)
            })
            .collect();
        let mut maxima = vec![f64::NEG_INFINITY; dims];
        for (_, values) in &order {
            for (high, &x) in maxima.iter_mut().zip(values) {
                *high = high.max(x);
            }
        }
        let mut right = vec![f64::NEG_INFINITY; n * dims];
        let mut left = vec![f64::NEG_INFINITY; dims];
        let mut span = 0.;
        let mut split = (None, n / 2);
        // Require a bounded aspect ratio. Even a single extreme outlier
        // cannot make a chain whose depth is linear in inventory size.
        let margin = n.div_ceil(16);
        for axis in 0..dims {
            order
                .sort_unstable_by(|a, b| b.1[axis].total_cmp(&a.1[axis]).then(a.0.id.cmp(&b.0.id)));
            right[(n - 1) * dims..].copy_from_slice(&order[n - 1].1);
            for i in (1..n - 1).rev() {
                for (j, &x) in order[i].1.iter().enumerate() {
                    right[i * dims + j] = x.max(right[(i + 1) * dims + j]);
                }
            }
            left.fill(f64::NEG_INFINITY);
            for i in 1..=n - margin {
                let mut loss = 0.;
                for (j, &x) in order[i - 1].1.iter().enumerate() {
                    left[j] = left[j].max(x);
                    loss += (maxima[j] - left[j]) * i as f64
                        + (maxima[j] - right[i * dims + j]) * (n - i) as f64;
                }
                if i >= margin && loss > span {
                    span = loss;
                    split = (Some(axis), i);
                }
            }
        }
        if let (Some(axis), _) = split {
            order
                .sort_unstable_by(|a, b| b.1[axis].total_cmp(&a.1[axis]).then(a.0.id.cmp(&b.0.id)));
            for (dest, (piece, _)) in items.iter_mut().zip(order) {
                *dest = piece;
            }
        } else {
            items.sort_unstable_by_key(|p| p.id);
        }
        (split.1, span / n as f64)
    }

    pub(super) fn cluster(&mut self, items: &mut [&'a Piece], free: bool) -> usize {
        let mut physical = 0u128;
        let mut hist = if free { vec![0; self.keys] } else { vec![] };
        for &p in items.iter() {
            let k = key(p);
            physical |= 1u128 << k;
            if free {
                hist[k] += 1;
            }
        }
        let item = items[0];
        let uniform = items[1..].iter().all(|p| {
            p.rolls.len() == item.rolls.len()
                && p.rolls
                    .iter()
                    .zip(&item.rolls)
                    .all(|(&(a, x), &(b, y))| a == b && x.to_bits() == y.to_bits())
        });
        let [mut low, mut high] = if uniform {
            [items[0].clone(), items[0].clone()]
        } else {
            endpoints(items)
        };
        if free {
            low.set = SetName::Empty;
            high.set = SetName::Empty;
        }
        let min_id = items.iter().map(|p| p.id).min().unwrap();

        let mut span = 0.;
        let children = if items.len() > 1 {
            let (mid, gain) = if uniform {
                items.sort_unstable_by_key(|p| p.id);
                (items.len() / 2, 0.)
            } else {
                self.split(items)
            };
            span = gain;
            let (a, b) = items.split_at_mut(mid);
            Some([self.cluster(a, free), self.cluster(b, free)])
        } else {
            None
        };
        let id = self.nodes.len();
        self.nodes.push(Node {
            high,
            low,
            item,
            uniform,
            children,
            min_id,
            size: items.len(),
            span,
            sets: physical,
            hist: hist.into_boxed_slice(),
        });
        id
    }
}
