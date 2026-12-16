//! A capped recharge ratio can take far fewer values than there are
//! five-piece builds. Enumerate those inputs once to bound the *same*
//! powf call used for scoring, without assuming it is monotone or that
//! two rounded squarings would produce an upper bound.
use super::*;
use crate::interval::Interval;

pub(super) struct CappedPower {
    pub node: Id,
    maxima: Vec<(f64, f64)>,
}

impl CappedPower {
    pub fn range(&self, hi: f64) -> Option<Interval> {
        // A prefix maximum covers all possible values up to hi, even
        // if the synthetic high corner itself is not an attainable input.
        let end = self.maxima.partition_point(|&(x, _)| x <= hi);
        Some(Interval::new(0., self.maxima[end.checked_sub(1)?].1))
    }
}

impl Plan {
    pub(crate) fn prepare_power(&mut self, pools: &[Vec<&Piece>; 5]) {
        self.power = self.nodes.iter().enumerate().find_map(|(id, n)| {
            let Op::Binary(Binary::Pow, ratio, exponent) = n.op else {
                return None;
            };
            let Op::Constant(power) = self.nodes[exponent].op else {
                return None;
            };
            if !matches!(power, 2. | 4.) {
                return None;
            }
            let Op::Binary(Binary::Min, quotient, cap) = self.nodes[ratio].op else {
                return None;
            };
            let Op::Constant(1.) = self.nodes[cap].op else {
                return None;
            };
            let Op::Binary(Binary::Div, input, divisor) = self.nodes[quotient].op else {
                return None;
            };
            let Op::Property(state, Stat::Recharge) = self.nodes[input].op else {
                return None;
            };
            let Op::Constant(gate) = self.nodes[divisor].op else {
                return None;
            };
            let base = &self.states[state];
            if gate <= 0. || !gate.is_finite() {
                return None;
            }
            base.recharge_levels(0.)?;
            let mut maxima = Vec::new();
            for sum in recharge_sums(pools)? {
                for recharge in base.recharge_levels(sum)? {
                    let raw = recharge / gate;
                    if !raw.is_finite() || raw < 0. {
                        return None;
                    }
                    let x = raw.min(1.);
                    let value = Binary::Pow.eval(x, power);
                    if !value.is_finite() || value < 0. {
                        return None;
                    }
                    maxima.push((x, value));
                }
            }
            maxima.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let mut best = 0_f64;
            for (_, y) in &mut maxima {
                best = best.max(*y);
                *y = best;
            }
            Some(CappedPower { node: id, maxima })
        });
    }
}

/// Dynamic programming in the panel's slot and within-piece roll order.
/// Deduplicate only bit-identical partial sums. Large, highly irregular
/// inventories can still use the ordinary unit interval without this index.
fn recharge_sums(pools: &[Vec<&Piece>; 5]) -> Option<Vec<f64>> {
    const MAX_TERMS: usize = 1 << 18;
    let mut sums = vec![0_f64];
    for pool in pools {
        let mut choices: Vec<Vec<_>> = pool
            .iter()
            .map(|p| {
                p.rolls
                    .iter()
                    .filter_map(|&(key, x)| (key == Stat::Recharge).then_some(x.to_bits()))
                    .collect()
            })
            .collect();
        choices.sort_unstable();
        choices.dedup();
        let count = sums.len().checked_mul(choices.len())?;
        if count == 0 || count > MAX_TERMS {
            return None;
        }
        let mut next = Vec::with_capacity(count);
        for x in sums {
            for rolls in &choices {
                next.push(rolls.iter().fold(x, |x, &bits| x + f64::from_bits(bits)));
            }
        }
        next.sort_unstable_by(f64::total_cmp);
        next.dedup_by(|a, b| a.to_bits() == b.to_bits());
        sums = next;
    }
    Some(sums)
}
