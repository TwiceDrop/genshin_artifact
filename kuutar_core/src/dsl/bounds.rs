//! Bounds for compiled targets that cannot be evaluated at just one
//! optimistic panel. Every node, including an unselected arm of select,
//! must be safe because the evaluator is eager.
use super::*;
use crate::interval::Interval;

#[derive(Default)]
pub(super) struct Buffers {
    states: Vec<[Panel; 2]>,
    hits: Vec<(Damage, Damage)>,
    deltas: Vec<(Damage, Damage)>,
    values: Vec<Interval>,
}

/// A subtraction may only share factors when both hits have the same
/// panel state, skill, options and requested component. A scalar register
/// can occur more than once in the recipe, so bind by hit identity.
#[derive(Default)]
pub(super) struct PairedHits {
    pairs: Vec<(usize, usize)>,
    singles: Vec<usize>,
    differences: Vec<Option<(usize, Component)>>,
}

impl Plan {
    pub(crate) fn has_catalysis_pairs(&self) -> bool {
        !self.paired.pairs.is_empty()
    }

    pub(crate) fn prepare_ranges(&mut self, pools: &[Vec<&Piece>; 5]) {
        self.prepare_power(pools);
        let mut links = vec![None; self.hits.len()];
        let mut paired = PairedHits::default();
        for (id, node) in self.nodes.iter().enumerate() {
            let Op::Binary(Binary::Sub, a, b) = node.op else {
                continue;
            };
            let (Op::Hit(ri, part), Op::Hit(ni, other)) = (self.nodes[a].op, self.nodes[b].op)
            else {
                continue;
            };
            if part != other || ri == ni {
                continue;
            }
            let ((rs, Bound::Catalog(reaction)), (ns, Bound::Catalog(normal))) =
                (&self.hits[ri], &self.hits[ni])
            else {
                continue;
            };
            if rs != ns || !reaction.is_catalysis_of(normal) {
                continue;
            }
            let index = match (links[ri], links[ni]) {
                (None, None) => {
                    let idx = paired.pairs.len();
                    paired.pairs.push((ri, ni));
                    links[ri] = Some(idx);
                    links[ni] = Some(idx);
                    idx
                }
                (Some(i), Some(j)) if i == j => i,
                _ => continue,
            };
            if paired.differences.is_empty() {
                paired.differences.resize(self.nodes.len(), None);
            }
            paired.differences[id] = Some((index, part));
        }
        if !paired.pairs.is_empty() {
            paired.singles = (0..self.hits.len())
                .filter(|&i| links[i].is_none())
                .collect();
        }
        self.paired = paired;
    }

    pub(crate) fn supports_ranges(&self, built_in: bool) -> bool {
        self.states.iter().all(Loadout::supports_interval_bounds)
            && self.nodes.iter().all(|n| match n.op {
                Op::Unary(Unary::Neg, _) => false,
                // Retain full traversal for custom variable denominators.
                Op::Binary(Binary::Div, _, d) if !built_in => {
                    matches!(self.nodes[d].op, Op::Constant(_))
                }
                _ => true,
            })
    }

    pub(crate) fn range_upper(
        &self,
        low: &[&Piece],
        high: &[&Piece],
        lo: &Panel,
        hi: &Panel,
        scratch: &mut Scratch,
    ) -> Option<f64> {
        let buf = &mut scratch.ranges;
        buf.states.clear();
        for state in &self.states[1..] {
            buf.states.push(state.equip_bounds(low, high)?);
        }
        let panels = |i: usize| {
            if i == 0 {
                (lo, hi)
            } else {
                let [l, h] = &buf.states[i - 1];
                (l, h)
            }
        };
        let range = |(state, hit): &(usize, Bound)| {
            let (l, h) = panels(*state);
            match hit {
                Bound::Catalog(skill) => skill.damage_range(l, h),
                Bound::Specific(skill) => skill.damage_range(l, h),
            }
        };
        if self.has_catalysis_pairs() {
            let zero = Damage {
                expectation: 0.,
                critical: 0.,
                non_critical: 0.,
            };
            buf.hits.resize(self.hits.len(), (zero, zero));
            buf.deltas.clear();
            for &(ri, ni) in &self.paired.pairs {
                let (state, Bound::Catalog(reaction)) = &self.hits[ri] else {
                    unreachable!()
                };
                let (l, h) = panels(*state);
                let pair = reaction.catalysis_ranges(l, h)?;
                buf.hits[ri] = pair.reaction;
                buf.hits[ni] = pair.normal;
                buf.deltas.push(pair.delta);
            }
            for &i in &self.paired.singles {
                buf.hits[i] = range(&self.hits[i])?;
            }
        } else {
            buf.hits.clear();
            for hit in &self.hits {
                buf.hits.push(range(hit)?);
            }
        }
        let values = &mut buf.values;
        values.clear();
        for n in &self.nodes {
            let v = match n.op {
                Op::Constant(x) => Interval::point(x),
                Op::Hit(i, part) => {
                    let (l, h) = buf.hits[i];
                    Interval::new(part.get(l), part.get(h))
                }
                Op::Property(state, key) => {
                    let (l, h) = panels(state);
                    Interval::new(l[key], h[key])
                }
                Op::SetFour(state, name) => {
                    // Set identity is fixed for every repeated group. The
                    // wildcard slots are pairwise distinct singletons.
                    Interval::point(f64::from(panels(state).0.has_four_piece(name)))
                }
                Op::Transform(state, rule) => {
                    let (l, h) = panels(state);
                    let (a, b) = rule.range(l, h)?;
                    Interval::new(a, b)
                }
                Op::Unary(Unary::Floor, i) => {
                    Interval::new(values[i].lo.floor(), values[i].hi.floor())
                }
                Op::Unary(Unary::Ln, i) => log_range(values[i])?,
                Op::Unary(_, _) => return None,
                Op::Binary(Binary::Sub, a, b) => {
                    if let Some(&(index, part)) = self
                        .paired
                        .differences
                        .get(values.len())
                        .and_then(Option::as_ref)
                    {
                        let (l, h) = buf.deltas[index];
                        Interval::new(part.get(l), part.get(h))
                    } else {
                        values[a] - values[b]
                    }
                }
                Op::Binary(Binary::Pow, a, b) => {
                    let base = values[a];
                    match &self.power {
                        Some(table)
                            if table.node == values.len() && base.lo >= 0. && base.lo < base.hi =>
                        {
                            table.range(base.hi)?
                        }
                        _ => Binary::Pow.range(base, values[b])?,
                    }
                }
                Op::Binary(op, a, b) => op.range(values[a], values[b])?,
                Op::Select(test, yes, no) => {
                    let x = values[test];
                    if x.lo > 0. || x.hi < 0. {
                        values[yes]
                    } else if x.lo == x.hi {
                        values[no]
                    } else {
                        values[yes].hull(values[no])
                    }
                }
            };
            if !v.finite() {
                return None;
            }
            values.push(v);
        }
        Some(values[self.target?].hi)
    }
}

impl Binary {
    fn range(self, a: Interval, b: Interval) -> Option<Interval> {
        use Binary::*;
        Some(match self {
            Add => a + b,
            Sub => a - b,
            Mul => a * b,
            Div => a / b,
            Min => a.min(b),
            Max => a.max(b),
            Greater => Interval::new(f64::from(a.lo > b.hi), f64::from(a.hi > b.lo)),
            // Both built-in powers apply to capped ratios. For a varying
            // ratio use the full unit range. At a single point keep the
            // scorer’s powf call (never replace it with repeated products).
            Pow if a.lo == a.hi && b.lo == b.hi => Interval::point(self.eval(a.lo, b.lo)),
            Pow if b.lo == b.hi && matches!(b.lo, 2. | 4.) && a.lo >= 0. && a.hi <= 1. => {
                Interval::new(0., 1.)
            }
            _ => return None,
        })
    }
}

/// For u >= 1, 2(u-1)/(u+1) <= ln(u) <= (u-1/u)/2.
/// Both inequalities reverse below one, by substituting 1/u. They follow
/// by differentiation from equality at 1. Taking eight outward-rounded
/// square roots keeps both rational bounds close, even at very large hits.
/// Ranking always uses the original ln call, including for exact points.
fn log_range(x: Interval) -> Option<Interval> {
    if x.lo <= 0. {
        return None;
    }
    if x.lo == x.hi {
        return Some(Interval::point(x.lo.ln()));
    }
    let (mut a, mut b) = (x.lo, x.hi);
    for _ in 0..8 {
        a = a.sqrt().next_down();
        b = b.sqrt().next_up();
    }
    let lower = if a >= 1. {
        (2. * (a - 1.).next_down() / (a + 1.).next_up()).next_down()
    } else {
        (a - (1. / a).next_up()).next_down() * 0.5
    };
    let upper = if b >= 1. {
        (b - (1. / b).next_down()).next_up() * 0.5
    } else {
        (2. * (b - 1.).next_up() / (b + 1.).next_up()).next_up()
    };
    Some(Interval::new(lower * 256., upper * 256.))
}
