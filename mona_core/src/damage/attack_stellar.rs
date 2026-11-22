use crate::attribute::{Attribute, AttributeCommon, AttributeName};
use crate::common::{DamageResult, Element};
use crate::enemies::Enemy;

/// One character-owned hit. "flat" is added after all base and mastery factors.
pub struct AttackStellarHit {
    pub element: Element,
    pub swirl: bool,
    pub ratio: f64,
    pub independent: f64,
    pub base_bonus: f64,
    pub bonus: f64,
    pub flat: f64,
    pub crit_rate: f64,
    pub crit_damage: f64,
    pub elevation: f64,
    pub coefficient: f64,
}

impl AttackStellarHit {
    pub fn calculate<A: Attribute>(&self, a: &A, enemy: &Enemy) -> DamageResult {
        use AttributeName::*;
        let read = |name| a.get_value(name);
        let cryo = self.element == Element::Cryo;
        let (base, bonus, flat, critical, critical_damage, elevation) = if self.swirl {
            (
                StellarSwirlBaseBonus,
                StellarSwirlBonus,
                StellarSwirlFlat,
                StellarSwirlCritRate,
                StellarSwirlCritDamage,
                StellarSwirlElevation,
            )
        } else {
            (
                StellarConductBaseBonus,
                EnhanceStellarSuperconduct,
                StellarConductFlat,
                StellarConductCritRate,
                StellarConductCritDamage,
                StellarConductElevation,
            )
        };
        let independent = self.independent
            * if self.swirl {
                1.0 + read(StellarSwirlIndependentBaseMultiplier)
            } else {
                1.0
            };
        let coefficient = self.coefficient
            + if self.swirl {
                0.0
            } else {
                read(StellarConductBaseMultiplier)
            };
        let em = a.get_em_all().max(0.0);
        let main = a.get_atk()
            * self.ratio
            * independent
            * coefficient
            * (1.0 + self.base_bonus + read(base))
            * (1.0 + 6.0 * em / (2000.0 + em) + self.bonus + read(bonus));
        let scoped_flat = if self.swirl {
            0.0
        } else {
            read(if cryo {
                StellarConductFlatCryo
            } else {
                StellarConductFlatElectro
            })
        };
        let res = enemy.get_resistance_ratio(
            self.element,
            read(ResMinusBase) + read(AttributeName::res_minus_name_by_element(self.element)),
        );
        let n = (main + self.flat + read(flat) + scoped_flat)
            * res
            * (1.0 + self.elevation + read(elevation));
        let cr = (read(CriticalBase)
            + read(CriticalAttacking)
            + read(AttributeName::critical_rate_name_by_element(self.element))
            + read(critical)
            + self.crit_rate)
            .clamp(0.0, 1.0);
        let scoped_cd = if self.swirl {
            0.0
        } else {
            read(if cryo {
                StellarConductCritDamageCryo
            } else {
                StellarConductCritDamageElectro
            })
        };
        let cd = read(CriticalDamageBase)
            + read(AttributeName::critical_damage_name_by_element(self.element))
            + read(critical_damage)
            + scoped_cd
            + self.crit_damage;
        DamageResult {
            non_critical: n,
            critical: n * (1.0 + cd),
            expectation: n * (1.0 + cr * cd),
            is_heal: false,
            is_shield: false,
        }
    }
}
