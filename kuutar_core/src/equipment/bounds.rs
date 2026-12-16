//! Enclose equipment effects before applying the objective. Set membership
//! and application order are fixed throughout one search branch.
use super::Loadout;
use crate::{
    branches::Conversion,
    interval::Interval,
    panel::{
        Panel, Piece,
        Stat::{self, *},
    },
};

impl Loadout {
    /// For a static loadout, recharge is base + the ordered roll sum
    /// followed by zero, one or two pair bonuses. Include every count
    /// even when a particular pair cannot occur with those rolls.
    pub(crate) fn recharge_levels(&self, rolls: f64) -> Option<[f64; 3]> {
        if !self.weapon.is_static() || self.conversion.is_some() || self.role_conversion.is_some() {
            return None;
        }
        let base = self.base[Recharge] + rolls;
        let first = base + super::sets::RECHARGE_PAIR;
        Some([base, first, first + super::sets::RECHARGE_PAIR])
    }

    pub(crate) fn supports_interval_bounds(&self) -> bool {
        self.supports_roll_bounds()
            && self
                .role_conversion
                .as_ref()
                .is_none_or(|c| c.within_magnitude(Self::bound_limit()))
    }

    /// The search supplies ordered roll envelopes for the same active
    /// sets after checking supports_interval_bounds(). Failure invalidates
    /// the proof. A real error still gets the five candidate identifiers.
    pub(crate) fn equip_bounds(&self, low: &[&Piece], high: &[&Piece]) -> Option<[Panel; 2]> {
        let mut lo = self.base.clone();
        let mut hi = self.base.clone();
        let emblem = self.apply_rolls_and_sets(&mut lo, low, None, None).ok()?;
        self.apply_rolls_and_sets(&mut hi, high, None, None).ok()?;
        self.weapon.apply_bounds(&mut lo, &mut hi)?;
        if let Some(conversion) = &self.role_conversion {
            conversion.apply_bounds(&mut lo, &mut hi)?;
            lo.finish().ok()?;
            hi.finish().ok()?;
        }
        if let Some(conversion) = &self.conversion {
            conversion.apply_bounds(&mut lo, &mut hi)?;
            lo.finish().ok()?;
            hi.finish().ok()?;
        }
        if emblem {
            Self::apply_emblem(&mut lo);
            Self::apply_emblem(&mut hi);
            if !lo[BonusElementalBurst].is_finite() || !hi[BonusElementalBurst].is_finite() {
                return None;
            }
        }
        Some([lo, hi])
    }
}

impl Conversion {
    // Used to choose a split, never to certify a bound.
    pub(super) fn input_stat(&self) -> Stat {
        match self {
            Self::Mizuki { .. } | Self::Lauma { .. } | Self::Yae | Self::Mitya => ElementalMastery,
            Self::Alyosha => Recharge,
            Self::Sandrone { .. }
            | Self::Odette { .. }
            | Self::Traveler { .. }
            | Self::Vesna
            | Self::Anastasya
            | Self::Danica { .. } => ATK,
        }
    }

    fn apply_bounds(&self, lo: &mut Panel, hi: &mut Panel) -> Option<()> {
        match *self {
            // These conversions use nonnegative coefficients, optional
            // thresholds and caps. Their input stats are already ordered.
            Self::Mizuki { .. }
            | Self::Lauma { .. }
            | Self::Yae
            | Self::Mitya
            | Self::Alyosha
            | Self::Vesna
            | Self::Anastasya => {
                self.apply(lo);
                self.apply(hi);
            }
            Self::Odette { .. }
            | Self::Sandrone { .. }
            | Self::Traveler { .. }
            | Self::Danica { .. } => {
                // The exact calculation first adds secondary ATK to total
                // ATK and then subtracts it. Do not cancel the rounded terms.
                let a = lo[ATKFromSecondaryConversion];
                let b = hi[ATKFromSecondaryConversion];
                if !(Interval::new(lo[ATK], hi[ATK]) - Interval::new(a, b)).finite() {
                    return None;
                }
                if let Self::Danica { guard, ode } = *self {
                    // Danica both reads and writes the secondary grant. Only
                    // the subtracted input crosses over to the other end.
                    crate::branches::convert_danica_from(lo, guard, ode, b);
                    crate::branches::convert_danica_from(hi, guard, ode, a);
                } else {
                    lo.swap_secondary_attack(hi);
                    self.apply(lo);
                    self.apply(hi);
                    lo.swap_secondary_attack(hi);
                }
            }
        }
        Some(())
    }
}
