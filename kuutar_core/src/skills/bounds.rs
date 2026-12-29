use super::*;
use crate::interval::Interval;

impl Scale {
    fn range(&self, lo: &Panel, hi: &Panel) -> Interval {
        let stat = |s| Interval::new(lo[s], hi[s]);
        let secondary = if self.exclude_secondary {
            stat(ATKFromSecondaryConversion)
        } else {
            Interval::point(0.)
        };
        let raw = stat(self.stat) - secondary - self.offset;
        let units = if self.per_thousand {
            let value = raw / 1000.;
            Interval::new(value.lo.floor(), value.hi.floor())
        } else {
            raw
        };
        let result = units * self.ratio + self.intercept;
        // Scale uses infinite limits to mean no clamp on that side.
        Interval::new(
            result.lo.clamp(self.min, self.max),
            result.hi.clamp(self.min, self.max),
        )
    }
}

impl Conversion {
    pub(crate) fn within_magnitude(&self, limit: f64) -> bool {
        self.changes.iter().all(|(_, s)| {
            [s.ratio, s.offset, s.intercept]
                .iter()
                .all(|v| v.abs() <= limit)
                && (s.min == f64::NEG_INFINITY || s.min.abs() <= limit)
                && (s.max == f64::INFINITY || s.max.abs() <= limit)
                && s.min <= s.max
        })
    }

    pub(crate) fn apply_bounds(&self, lo: &mut Panel, hi: &mut Panel) -> Option<()> {
        for (key, term) in &self.changes {
            let value = term.range(lo, hi);
            if !value.finite() {
                return None;
            }
            lo.add(&self.role, *key, value.lo);
            hi.add(&self.role, *key, value.hi);
        }
        Some(())
    }
}

impl Prepared {
    /// Bind the same shifts as terms(), using both extrema for products
    /// and opposite endpoints when excluding secondary conversion.
    fn adjustment_range(&self, lo: &Panel, hi: &Panel) -> Option<(Adjustment, Adjustment)> {
        let mut low = self.adj;
        let mut high = self.adj;
        let p = |key| Interval::new(lo[key], hi[key]);
        let add = |a: &mut f64, b: &mut f64, term: Interval| {
            let sum = Interval::new(*a, *b) + term;
            *a = sum.lo;
            *b = sum.hi;
            sum.finite().then_some(())
        };
        add(
            &mut low.scaling,
            &mut high.scaling,
            self.hp * p(HP) + self.def * p(DEF),
        )?;
        for shift in &self.shifts {
            match shift {
                Shift::Flat(s) => add(&mut low.flat, &mut high.flat, s.range(lo, hi))?,
                Shift::Bonus(s) => add(&mut low.bonus, &mut high.bonus, s.range(lo, hi))?,
                Shift::Crit(s) => add(
                    &mut low.critical_rate,
                    &mut high.critical_rate,
                    s.range(lo, hi),
                )?,
                Shift::HealingToHp => add(
                    &mut low.scaling,
                    &mut high.scaling,
                    p(HP) * p(HealingBonus) * 0.15,
                )?,
                Shift::CappedHpToAtk { ratio, base_cap } => {
                    let capped = (p(HP) * *ratio).min(p(ATKBase) * *base_cap);
                    add(
                        &mut low.scaling,
                        &mut high.scaling,
                        self.hit.def.atk * capped,
                    )?;
                }
                Shift::AttackRatio(s) => add(
                    &mut low.scaling,
                    &mut high.scaling,
                    p(ATK) * s.range(lo, hi),
                )?,
            }
        }
        Some((low, high))
    }

    /// The caller also checks panel state and requested damage component.
    /// Do not accept a different skill, option, shift or adjustment.
    pub(crate) fn is_catalysis_of(&self, normal: &Self) -> bool {
        if self.kind != "damage"
            || self.direct.is_some()
            || self.hit.def.shield
            || !matches!(self.hit.branch, Branch::Aggravate | Branch::Spread)
        {
            return false;
        }
        let mut plain = self.clone();
        plain.hit.branch = Branch::Normal;
        plain == *normal
    }

    pub(crate) fn catalysis_ranges(
        &self,
        lo: &Panel,
        hi: &Panel,
    ) -> Option<crate::hit::CatalysisRanges> {
        let (low, high) = self.adjustment_range(lo, hi)?;
        self.hit.catalysis_ranges(lo, hi, low, high)
    }

    pub(crate) fn damage_range(&self, lo: &Panel, hi: &Panel) -> Option<(Damage, Damage)> {
        let (low, high) = self.adjustment_range(lo, hi)?;
        let scale = || {
            self.hit
                .scaling_range(lo, hi, Interval::new(low.scaling, high.scaling))
        };
        if let Some(kind) = self.direct {
            // direct_terms adds each modifier in the order used by compute.
            // Only enemy resistance subtracts panel entries, reversing the
            // endpoints. Multiplication and the mastery quotient follow later.
            let (a, lower, max_res) = self.direct_terms(lo, kind, low);
            let (b, upper, min_res) = self.direct_terms(hi, kind, high);
            return Damage::direct_range(
                scale(),
                Interval::new(a.coefficient(), b.coefficient()),
                Interval::point(0.),
                (lower, upper),
                Interval::new(min_res, max_res),
                1. + Interval::new(lo[FinalDamageMultiplier], hi[FinalDamageMultiplier]),
            );
        }
        if matches!(self.kind, "heal" | "shield") {
            let shield = self.kind == "shield";
            let bonus = if shield {
                Interval::new(lo[ShieldStrength], hi[ShieldStrength])
            } else {
                Interval::new(lo[HealingBonus], hi[HealingBonus])
                    + Interval::new(lo[TargetIncomingHealingBonus], hi[TargetIncomingHealingBonus])
            };
            let amount = (scale() + self.hit.def.fixed + Interval::new(low.flat, high.flat))
                * (1. + bonus)
                * self.amount;
            return if shield {
                Damage::shield_range(amount)
            } else {
                let zero = Interval::point(0.);
                Damage::scaled_range(amount, zero, zero)
            };
        }
        self.hit.damage_range(lo, hi, low, high)
    }
}
