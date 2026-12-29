//! The same bound skill as in a real build, with a separate interval
//! for each varying panel property. No character-name dispatch in search.
use super::{stellar::{Independent,Reaction,Strike}, *};
use crate::{interval::Interval, panel::{elements,Stat}};

impl Prepared {
    pub(crate) fn damage_inputs(&self, add:&mut impl FnMut(Stat)) {
        match self.formula {
            Formula::Ordinary { hit, fixed_atk_ratio, .. } => {
                if hit.def.atk != 0. || fixed_atk_ratio != 0. || hit.def.category == BonusNormalAttack { add(ATK); }
                if hit.def.em != 0. || hit.branch != crate::hit::Branch::Normal { add(ReactionMastery); }
                if hit.def.category == BonusElementalBurst { add(Recharge); }
                add(elements(self.element).0);
            }
            Formula::Heal { stat, .. } => { add(stat); add(HealingBonus); }
            Formula::Moonbloom { .. } => add(ReactionMastery),
            Formula::Stellar(s) => {
                add(s.stat);
                add(ReactionMastery);
                if s.base_atk_ratio != 0. || s.danica_c6 || !matches!(s.independent,Independent::Fixed(_)) {
                    add(ATK);
                }
            }
        }
    }

    pub(crate) fn damage_range(&self, lo:&Panel, hi:&Panel) -> Option<(Damage,Damage)> {
        let prop = |s:Stat| Interval::new(lo[s],hi[s]);
        match self.formula {
            Formula::Ordinary { hit, adjustment, fixed_atk_ratio } => {
                let amt = adjustment.flat + fixed_atk_ratio * prop(ATK);
                let mut a = adjustment;
                let mut b = adjustment;
                a.flat=amt.lo;
                b.flat=amt.hi;
                hit.damage_range(lo, hi, a, b)
            }
            Formula::Stellar(strike) => strike.range(lo,hi),
            Formula::Heal { stat, ratio, fixed } => {
                let amount = (prop(stat)*ratio + fixed) * (1. + (prop(HealingBonus) + prop(TargetIncomingHealingBonus)));
                let value = |x| Damage { non_critical:x, critical:x, expectation:x };
                amount.finite().then(||(value(amount.lo),value(amount.hi)))
            }
            Formula::Moonbloom { ratio, prayer, target_res } => {
                // Prayer is a nonnegative talent coefficient. All the
                // other modifier entries are sums of panel values.
                if prayer < 0. { return None; }
                Damage::direct_range(
                    prop(ReactionMastery)*ratio,
                    Interval::point(DirectKind::LunarBloom.coefficient()),
                    Interval::point(0.),
                    (self.moonbloom_modifiers(lo,prayer),self.moonbloom_modifiers(hi,prayer)),
                    target_res - prop(ResMinusBase) - prop(ResMinusDendro),
                    1. + prop(FinalDamageMultiplier),
                )
            }
        }
    }
}

impl Strike {
    fn range(self,lo:&Panel, hi:&Panel) -> Option<(Damage,Damage)> {
        let prop = |s:Stat| Interval::new(lo[s],hi[s]);
        // All terms except resistance and the independent multiplier
        // are constants, sums, or increasing capped bonuses.
        let (a,mut l, res_high) = self.terms(lo);
        let (b,mut h, res_low) = self.terms(hi);
        let mut factor = match self.independent {
            Independent::Fixed(v) => Interval::point(v),
            mode => {
                let atk = match mode {
                    Independent::OdetteA4 => prop(ATK) - prop(ATKFromSecondaryConversion),
                    _ => prop(ATK),
                };
                if !atk.finite() { return None; }
                Interval::new(odette::independent_at(atk.lo),odette::independent_at(atk.hi))
            }
        };
        let independent = match self.reaction {
            Reaction::Swirl => StellarSwirlIndependentBaseMultiplier,
            Reaction::Conduct => StellarConductIndependentBaseMultiplier,
        };
        factor = factor * (1. + prop(independent));
        l.multiplier = factor.lo;
        h.multiplier = factor.hi;
        Damage::direct_range(
            prop(self.stat) * self.ratio,
            Interval::new(a.coefficient(),b.coefficient()),
            prop(ATK)*self.base_atk_ratio, (l,h), Interval::new(res_low,res_high),
            1. + prop(FinalDamageMultiplier),
        )
    }
}
