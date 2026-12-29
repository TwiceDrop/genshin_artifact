use super::*;
use crate::interval::Interval;

/// The numerator and denominator use the same mastery. Independent
/// extrema can badly overestimate a wide interval, but the rounded ratio
/// can reverse across adjacent floats, so evaluating endpoints alone fails.
#[inline]
pub(crate) fn mastery_ratio(x: Interval, n: f64, k: f64, b: f64) -> Interval {
    let numerator = n * x;
    let denominator = k * (x + b);
    if x.lo < 0. || x.lo == x.hi || n < 1. || n.fract() != 0. || k < 1. || b < 1. {
        // Keep exact point evaluations and reject any denominator spanning zero.
        return numerator / denominator;
    }
    // The real ratio is increasing. Before division, the numerator rounds
    // once (an integer times a subnormal is exact if still subnormal), the
    // normal denominator at most twice. With u = 2^-53 the relative factor
    // between a rounded endpoint and any worse interior point is bounded by
    // ((1+u)/(1-u))^3 < 1+7u. Scaling the denominator by 1±16u also covers
    // rounding that scale. Final division itself is monotone, even near zero.
    let margin = 8. * f64::EPSILON;
    Interval::new(
        numerator.lo / (denominator.lo * (1. + margin)),
        numerator.hi / (denominator.hi * (1. - margin)),
    )
}

pub(crate) struct CatalysisRanges {
    pub(crate) normal: (Damage, Damage),
    pub(crate) reaction: (Damage, Damage),
    pub(crate) delta: (Damage, Damage),
}

/// The same normal and catalyzed hit receive identical addends and factors.
/// Keep enclosing both separately. For the optional subtraction also carry
/// the exact real difference of the two already-rounded current values.
#[derive(Clone, Copy)]
struct Correlated<const TRACK: bool> {
    normal: Interval,
    reaction: Interval,
    diff: Interval,
}

impl<const TRACK: bool> Correlated<TRACK> {
    #[inline(always)]
    fn step(normal: Interval, reaction: Interval, diff: Interval) -> Self {
        if !TRACK {
            return Self {
                normal,
                reaction,
                diff,
            };
        }
        let mag = |a: Interval| a.lo.abs().max(a.hi.abs());
        let m = mag(normal).max(mag(reaction)).max(mag(diff));
        // Bound the local errors of both hits and the interval product.
        // M is the largest magnitude of any of these rounded results.
        // Let g be the spacing immediately above M (one subnormal unit
        // for zero, and use the final finite spacing at MAX). Each local
        // rounding costs at most g. Padding by >= 8g also covers rounding
        // the expansion itself, even across a power-of-two boundary.
        let pad = (m * (8. * f64::EPSILON)).max(f64::from_bits(8));
        let diff = Interval::new(diff.lo - pad, diff.hi + pad);
        Self {
            normal,
            reaction,
            diff,
        }
    }

    #[inline(always)]
    fn new(prefix: Interval, added: Interval) -> Self {
        Self::step(prefix + 0., prefix + added, added)
    }
    #[inline(always)]
    fn add(self, x: Interval) -> Self {
        Self::step(self.normal + x, self.reaction + x, self.diff)
    }
    #[inline(always)]
    fn after(self, x: Interval) -> Self {
        Self::step(x + self.normal, x + self.reaction, self.diff)
    }
    #[inline(always)]
    fn mul(self, x: Interval) -> Self {
        Self::step(self.normal * x, self.reaction * x, self.diff * x)
    }
}

impl Correlated<true> {
    fn delta(self) -> Option<Interval> {
        // Only the last subtraction is actually rounded in the target.
        // Intersect here, never during propagation of the real difference.
        // Both endpoints are floats, so rounding a value inside stays inside.
        let broad = self.reaction - self.normal;
        if !broad.finite() {
            return None;
        }
        // Overflow of the optional error envelope alone cannot hide a
        // failure of either hit or the original broad subtraction.
        if !self.diff.finite() {
            return Some(broad);
        }
        let tight = Interval::new(broad.lo.max(self.diff.lo), broad.hi.min(self.diff.hi));
        tight.finite().then_some(tight)
    }

    fn components(self, rate: Interval, crit: Interval) -> Option<CatalysisRanges> {
        let reaction = Damage::scaled_range(self.reaction, rate, crit)?;
        let normal = Damage::scaled_range(self.normal, rate, crit)?;
        let plain = self.delta()?;
        let critical = self.mul(1. + crit).delta()?;
        let expectation = self.mul(1. + rate.clamp(0., 1.) * crit).delta()?;
        Some(CatalysisRanges {
            normal,
            reaction,
            delta: (
                Damage {
                    non_critical: plain.lo,
                    critical: critical.lo,
                    expectation: expectation.lo,
                },
                Damage {
                    non_critical: plain.hi,
                    critical: critical.hi,
                    expectation: expectation.hi,
                },
            ),
        })
    }
}

impl Hit {
    pub(crate) fn scaling_range(&self, lo: &Panel, hi: &Panel, extra: Interval) -> Interval {
        self.def.atk * Interval::new(lo[ATK], hi[ATK])
            + self.def.em * Interval::new(lo[ReactionMastery], hi[ReactionMastery])
            + extra
    }

    /// Follow factors_and_bonus and Breakdown::damage in their evaluation
    /// order. Every interval encloses independently varying panel entries.
    pub(crate) fn damage_range(
        &self,
        lo: &Panel,
        hi: &Panel,
        low: Adjustment,
        high: Adjustment,
    ) -> Option<(Damage, Damage)> {
        if self.def.shield {
            let scaling = self.scaling_range(lo, hi, Interval::new(low.scaling, high.scaling));
            let shield = Interval::new(lo[ShieldStrength], hi[ShieldStrength]);
            return Damage::shield_range((scaling + self.def.fixed) * (1. + shield));
        }
        let (amount, rate, crit) = self.ranges::<false>(lo, hi, low, high)?;
        Damage::scaled_range(amount.reaction, rate, crit)
    }

    pub(crate) fn catalysis_ranges(
        &self,
        lo: &Panel,
        hi: &Panel,
        low: Adjustment,
        high: Adjustment,
    ) -> Option<CatalysisRanges> {
        debug_assert!(matches!(self.branch, Branch::Aggravate | Branch::Spread));
        let (amount, rate, crit) = self.ranges::<true>(lo, hi, low, high)?;
        amount.components(rate, crit)
    }

    #[inline(always)]
    fn ranges<const PAIR: bool>(
        &self,
        lo: &Panel,
        hi: &Panel,
        low: Adjustment,
        high: Adjustment,
    ) -> Option<(Correlated<PAIR>, Interval, Interval)> {
        let p = |key| Interval::new(lo[key], hi[key]);
        let adj = Interval::new;
        let d = self.def;
        let scaling = self.scaling_range(lo, hi, adj(low.scaling, high.scaling));
        let (element, res_down) = elements(d.element);
        let zero = Interval::point(0.);
        let (ratio, flat, cr, cd) = self
            .category_keys()
            .ok()?
            .map_or((zero, zero, zero, zero), |(a, b, c, d)| {
                (p(a), p(b), p(c), p(d))
            });
        let category = ratio * p(ATK)
            + match d.category {
                BonusNormalAttack => {
                    p(HPRatioNormalAttack) * p(HP) + p(DEFRatioNormalAttack) * p(DEF)
                }
                BonusChargedAttack => p(DEFRatioChargedAttack) * p(DEF),
                BonusElementalSkill => p(DEFRatioElementalSkill) * p(DEF),
                _ => zero,
            };
        let defense = (self.owner_level + 100.)
            / (self.owner_level
                + 100.
                + (self.target_level + 100.)
                    * (1. - p(DefMinus) - adj(low.def_minus, high.def_minus))
                    * (1. - p(DefPenetration) - adj(low.def_penetration, high.def_penetration)));
        let raw =
            self.target_res - p(ResMinusBase) - p(res_down) - adj(low.res_minus, high.res_minus);
        let res = Interval::new(resistance(raw.hi), resistance(raw.lo));
        let em = p(ReactionMastery);
        let one = Interval::point(1.);
        let (amp, additive) = match self.branch {
            Branch::Normal => (one, zero),
            Branch::Vaporize | Branch::Melt => {
                let (reaction, bonus) = if self.branch == Branch::Vaporize {
                    (ManualReaction::Vaporize, EnhanceVaporize)
                } else {
                    (ManualReaction::Melt, EnhanceMelt)
                };
                let base = amplification(reaction, d.element, 0., 0.)?;
                (
                    base * (1. + mastery_ratio(em, 25., 9., 1400.) + p(bonus)),
                    zero,
                )
            }
            Branch::Aggravate | Branch::Spread => {
                let (ratio, key) = if self.branch == Branch::Spread {
                    (1.25, EnhanceSpread)
                } else {
                    (1.15, EnhanceAggravate)
                };
                let base = crate::reaction::level_base(self.owner_level as u8) * ratio;
                (one, base * (1. + mastery_ratio(em, 5., 1., 1200.) + p(key)))
            }
        };
        let prefix = d.fixed + p(ExtraDmgBase) + flat;
        let mut fixed = Correlated::<PAIR>::new(prefix, additive)
            .add(p(self.element_flat()))
            .add(adj(low.flat, high.flat));
        let mut bonus = p(BonusBase) + p(d.category) + p(element) + adj(low.bonus, high.bonus);
        if d.element != Element::Physical && d.category == BonusNormalAttack {
            bonus = bonus + p(BonusNormalAndElemental);
        }
        if d.category == BonusPlungingAttack && matches!(d.name, "Plunging2" | "Plunging3") {
            bonus = bonus + p(BonusPlungingImpact);
            fixed = fixed.add(p(ExtraDmgPlungingAttackLowHigh));
        }
        let (rate_lo, damage_lo) = lo.attack_crit(d.element);
        let (rate_hi, damage_hi) = hi.attack_crit(d.element);
        let body = (scaling + category) * (1. + p(IndependentBaseMultiplier));
        let amount = fixed
            .after(body)
            .mul(1. + bonus)
            .mul(amp)
            .mul(defense)
            .mul(res)
            .mul(1. + adj(low.final_bonus, high.final_bonus))
            .mul(1. + p(FinalDamageMultiplier));
        let rate = adj(rate_lo, rate_hi) + cr + adj(low.critical_rate, high.critical_rate);
        let damage =
            adj(damage_lo, damage_hi) + cd + adj(low.critical_damage, high.critical_damage);
        Some((amount, rate, damage))
    }
}
