use super::{direct, Formula, Prepared};
use crate::{
    input::Input,
    panel::{
        elements, Panel,
        Stat::{self, *},
    },
    special::{Damage, DirectKind, Modifiers},
    timeline::Element,
    Failure, Result,
};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Reaction {
    Swirl,
    Conduct,
}

impl Reaction {
    pub fn branch(self) -> &'static str {
        match self {
            Self::Swirl => "direct_stellarswirl",
            Self::Conduct => "direct_stellarconduct",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Independent {
    Fixed(f64),
    OdetteA4,
    OdetteTeam,
}

/// A direct stellar skill uses the attacking character's own stat and element.
/// Skill coefficients live in each character module, never in this dispatcher.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Strike {
    pub reaction: Reaction,
    pub stat: Stat,
    pub element: Element,
    pub target_res: f64,
    pub ratio: f64,
    pub extra_cd: f64,
    pub base_atk_ratio: f64,
    pub skill_bonus: f64,
    pub independent: Independent,
    pub swirl_coefficient: f64,
    pub conduct_coefficient: Option<f64>,
    pub danica_c6: bool,
}

impl Strike {
    pub fn from_atk(input: &Input, reaction: Reaction, element: Element, ratio: f64) -> Self {
        Self {
            reaction,
            stat: ATK,
            element,
            target_res: input.resistance(element),
            ratio,
            extra_cd: 0.,
            base_atk_ratio: 0.,
            skill_bonus: 0.,
            independent: Independent::Fixed(1.),
            swirl_coefficient: 1.,
            conduct_coefficient: None,
            danica_c6: false,
        }
    }

    pub fn prepare(self, name: &'static str, branch: &str) -> Result<Prepared> {
        if branch != self.reaction.branch() {
            return Err(Failure::unsupported(
                "skill.branch",
                format!("{name}.{branch}"),
            ));
        }
        Ok(Prepared {
            name,
            element: self.element,
            kind: "damage",
            formula: Formula::Stellar(self),
        })
    }

    fn multiplier(self, p: &Panel) -> f64 {
        match self.independent {
            Independent::Fixed(value) => value,
            Independent::OdetteA4 => super::odette::independent(p, false),
            Independent::OdetteTeam => super::odette::independent(p, true),
        }
    }

    fn clean(self, p: &Panel) -> f64 {
        if self.danica_c6 {
            (p[ATK] / 2000.).min(1.)
        } else {
            0.
        }
    }

    pub(super) fn terms(self, p: &Panel) -> (DirectKind, Modifiers, f64) {
        let (cr, cd) = p.attack_crit(self.element);
        let cd = cd + self.extra_cd;
        let multiplier = self.multiplier(p);
        let (kind, stats) = match self.reaction {
            Reaction::Swirl => (
                DirectKind::StellarSwirl {
                    coefficient: self.swirl_coefficient,
                },
                Modifiers {
                    mastery: p[ReactionMastery],
                    base_bonus: p[StellarSwirlBaseBonus],
                    reaction_bonus: p[StellarSwirlBonus] + self.skill_bonus,
                    multiplier: multiplier * (1. + p[StellarSwirlIndependentBaseMultiplier]),
                    flat: p[StellarSwirlFlat],
                    elevation: p[StellarSwirlElevation],
                    critical_rate: cr + p[StellarSwirlCritRate],
                    critical_damage: cd
                        + p[StellarSwirlCritDamage]
                        + match self.element {
                            Element::Cryo | Element::Hydro => p[StellarSwirlCritDamageHydroCryo],
                            _ => 0.,
                        },
                },
            ),
            Reaction::Conduct => {
                let (flat, crit) = match self.element {
                    Element::Cryo => (StellarConductFlatCryo, StellarConductCritDamageCryo),
                    Element::Electro => {
                        (StellarConductFlatElectro, StellarConductCritDamageElectro)
                    }
                    _ => unreachable!("conduct skills have Cryo or Electro ownership"),
                };
                let clean = self.clean(p);
                (
                    DirectKind::StellarConduct {
                        coefficient: self
                            .conduct_coefficient
                            .unwrap_or(1. + p[StellarConductBaseMultiplier]),
                    },
                    Modifiers {
                        mastery: p[ReactionMastery],
                        base_bonus: p[StellarConductBaseBonus],
                        reaction_bonus: p[EnhanceStellarSuperconduct] + self.skill_bonus,
                        multiplier: multiplier * (1. + p[StellarConductIndependentBaseMultiplier]),
                        flat: p[StellarConductFlat] + p[flat],
                        elevation: p[StellarConductElevation],
                        critical_rate: cr + p[StellarConductCritRate] + 0.1 * clean,
                        critical_damage: cd + p[StellarConductCritDamage] + p[crit] + clean,
                    },
                )
            }
        };
        let res = self.target_res - p[ResMinusBase] - p[elements(self.element).1];
        (kind, stats, res)
    }

    pub fn compute(self, p: &Panel, mut detail: Option<&mut Value>) -> Damage {
        let (kind, stats, res) = self.terms(p);
        let damage = direct(
            kind,
            p[self.stat],
            self.ratio,
            p[ATK] * self.base_atk_ratio,
            stats,
            res,
            1. + p[FinalDamageMultiplier],
            detail.as_deref_mut(),
        );
        if let Some(trace) = detail {
            let clean = self.clean(p);
            trace["skill_bonus"] = self.skill_bonus.into();
            trace["skill_cr"] = (0.1 * clean).into();
            trace["skill_cd"] = (self.extra_cd + clean).into();
            trace["skill_multiplier"] = self.multiplier(p).into();
            trace["scales_with_mastery"] = (self.stat == ReactionMastery).into();
            trace["fixed_coefficient"] = self.conduct_coefficient.is_some().into();
            trace["base_atk_ratio"] = self.base_atk_ratio.into();
        }
        damage
    }
}
