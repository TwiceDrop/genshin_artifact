use crate::{
    characters::SkillDef,
    error::finite,
    input::Input,
    panel::{elements, Panel, Stat, Stat::*},
    reaction::resistance,
    special::Damage,
    timeline::{amplification, Element, ManualReaction},
    Failure, Result,
};
use serde::Serialize;

mod bounds;
pub(crate) use bounds::{mastery_ratio, CatalysisRanges};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Branch {
    Normal,
    Vaporize,
    Melt,
    Aggravate,
    Spread,
}

impl Branch {
    pub(crate) fn allowed(self, element: Element, damage: bool) -> bool {
        use Element::*;
        match self {
            Self::Normal => true,
            Self::Melt => damage && matches!(element, Pyro | Cryo),
            Self::Vaporize => damage && matches!(element, Pyro | Hydro),
            Self::Aggravate => damage && element == Electro,
            Self::Spread => damage && element == Dendro,
        }
    }

    pub(crate) fn parse(key: &str) -> Result<Self> {
        Ok(match key {
            "normal" => Self::Normal,
            "vaporize" => Self::Vaporize,
            "melt" => Self::Melt,
            "aggravate" => Self::Aggravate,
            "spread" => Self::Spread,
            _ => return Err(Failure::unsupported("skill.reaction", key)),
        })
    }
}

#[derive(Serialize, Debug, Clone, Copy)]
pub struct Breakdown {
    pub scaling: f64,
    pub multiplier: f64,
    pub final_multiplier: f64,
    pub fixed: f64,
    pub bonus: f64,
    pub defense: f64,
    pub resistance: f64,
    pub amplification: f64,
    pub critical_rate: f64,
    pub critical_damage: f64,
}

/// Skill and enemy are fixed for the request. Panels vary with gear or segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub def: SkillDef,
    pub branch: Branch,
    pub owner_level: f64,
    pub target_level: f64,
    pub target_res: f64,
}

/// Per-hit changes only. Shared panel values remain immutable, including
/// when two reads of the same skill have different reaction or talent flags.
#[derive(Default, Debug, Copy, Clone, PartialEq)]
pub struct Adjustment {
    pub bonus: f64,
    pub def_penetration: f64,
    pub critical_damage: f64,
    pub critical_rate: f64,
    pub scaling: f64,
    pub flat: f64,
    pub res_minus: f64,
    pub def_minus: f64,
    pub final_bonus: f64,
}

impl Hit {
    #[inline]
    pub(crate) fn category_keys(&self) -> Result<Option<(Stat, Stat, Stat, Stat)>> {
        Ok(match self.def.category {
            BonusOther => None,
            category => Some(match category {
                BonusNormalAttack => (
                    ATKRatioNormalAttack,
                    ExtraDmgNormalAttack,
                    CriticalNormalAttack,
                    CriticalDamageNormalAttack,
                ),
                BonusChargedAttack => (
                    ATKRatioChargedAttack,
                    ExtraDmgChargedAttack,
                    CriticalChargedAttack,
                    CriticalDamageChargedAttack,
                ),
                BonusPlungingAttack => (
                    ATKRatioPlungingAttack,
                    ExtraDmgPlungingAttack,
                    CriticalPlungingAttack,
                    CriticalDamagePlungingAttack,
                ),
                BonusElementalSkill => (
                    ATKRatioElementalSkill,
                    ExtraDmgElementalSkill,
                    CriticalElementalSkill,
                    CriticalDamageElementalSkill,
                ),
                BonusElementalBurst => (
                    ATKRatioElementalBurst,
                    ExtraDmgElementalBurst,
                    CriticalElementalBurst,
                    CriticalDamageElementalBurst,
                ),
                other => return Err(Failure::unsupported("skill.category", format!("{other:?}"))),
            }),
        })
    }

    #[inline]
    pub(crate) fn element_flat(&self) -> Stat {
        match self.def.element {
            Element::Pyro => ExtraDmgPyro,
            Element::Cryo => ExtraDmgCryo,
            Element::Hydro => ExtraDmgHydro,
            Element::Electro => ExtraDmgElectro,
            Element::Dendro => ExtraDmgDendro,
            Element::Anemo => ExtraDmgAnemo,
            Element::Geo => ExtraDmgGeo,
            Element::Physical => ExtraDmgPhysical,
        }
    }

    pub fn prepare(input: &Input, def: SkillDef, branch: Branch) -> Result<Self> {
        if !branch.allowed(def.element, !def.shield) {
            return Err(Failure::unsupported(
                "skill.reaction",
                format!("{}.{branch:?}", def.name),
            ));
        }
        Ok(Self {
            def,
            branch,
            owner_level: input.character.level as f64,
            target_level: input.enemy_level(),
            target_res: input.resistance(def.element),
        })
    }

    #[inline]
    pub(crate) fn scaling(&self, p: &Panel, atk_ratio: f64, extra: f64) -> f64 {
        atk_ratio * p[ATK] + self.def.em * p[ReactionMastery] + extra
    }

    #[inline]
    pub(crate) fn factors(&self, p: &Panel, adj: Adjustment) -> Result<Breakdown> {
        Ok(self.factors_and_bonus(p, adj)?.0)
    }

    #[inline(always)]
    pub(crate) fn factors_and_bonus(&self, p: &Panel, adj: Adjustment) -> Result<(Breakdown, f64)> {
        let d = self.def;
        let scaling = self.scaling(p, d.atk, adj.scaling);
        if d.shield {
            Ok((
                Breakdown {
                    scaling,
                    multiplier: 1.,
                    final_multiplier: 1.,
                    fixed: d.fixed,
                    bonus: p[ShieldStrength],
                    defense: 1.,
                    resistance: 1.,
                    amplification: 1.,
                    critical_rate: 0.,
                    critical_damage: 0.,
                },
                0.,
            ))
        } else {
            let (element_bonus, res_down) = elements(d.element);
            let category = self.category_keys()?;
            let (ratio, flat, cr, cdmg) =
                category.map_or((0., 0., 0., 0.), |(a, b, c, d)| (p[a], p[b], p[c], p[d]));
            let category_scale = ratio * p[ATK]
                + match d.category {
                    BonusNormalAttack => {
                        p[HPRatioNormalAttack] * p[HP] + p[DEFRatioNormalAttack] * p[DEF]
                    }
                    BonusChargedAttack => p[DEFRatioChargedAttack] * p[DEF],
                    BonusElementalSkill => p[DEFRatioElementalSkill] * p[DEF],
                    _ => 0.,
                };
            let defense = (self.owner_level + 100.)
                / (self.owner_level
                    + 100.
                    + (self.target_level + 100.)
                        * (1. - p[DefMinus] - adj.def_minus)
                        * (1. - p[DefPenetration] - adj.def_penetration));
            let res = resistance(self.target_res - p[ResMinusBase] - p[res_down] - adj.res_minus);
            let amp = match self.branch {
                Branch::Normal | Branch::Aggravate | Branch::Spread => 1.,
                Branch::Melt => amplification(
                    ManualReaction::Melt,
                    d.element,
                    p[ReactionMastery],
                    p[EnhanceMelt],
                )
                .unwrap(),
                Branch::Vaporize => amplification(
                    ManualReaction::Vaporize,
                    d.element,
                    p[ReactionMastery],
                    p[EnhanceVaporize],
                )
                .unwrap(),
            };
            let multiplier = 1. + p[IndependentBaseMultiplier];
            let additive = match self.branch {
                Branch::Spread | Branch::Aggravate => {
                    let (ratio, key) = if self.branch == Branch::Spread {
                        (1.25, EnhanceSpread)
                    } else {
                        (1.15, EnhanceAggravate)
                    };
                    let em = p[ReactionMastery];
                    crate::reaction::level_base(self.owner_level as u8)
                        * ratio
                        * (1. + 5. * em / (em + 1200.) + p[key])
                }
                _ => 0.,
            };
            let element_flat = self.element_flat();
            let mut fixed =
                d.fixed + p[ExtraDmgBase] + flat + additive + p[element_flat] + adj.flat;
            let mut bonus = p[BonusBase] + p[d.category] + p[element_bonus] + adj.bonus;
            if d.element != Element::Physical && d.category == BonusNormalAttack {
                bonus += p[BonusNormalAndElemental];
            }
            if d.category == BonusPlungingAttack && matches!(d.name, "Plunging2" | "Plunging3") {
                bonus += p[BonusPlungingImpact];
                fixed += p[ExtraDmgPlungingAttackLowHigh];
            }
            let (rate, cd) = p.attack_crit(d.element);
            let rate = (rate + cr + adj.critical_rate).clamp(0., 1.);
            let cd = cd + cdmg + adj.critical_damage;
            let final_multiplier = (1. + adj.final_bonus) * (1. + p[FinalDamageMultiplier]);
            Ok((
                Breakdown {
                    scaling: scaling + category_scale,
                    multiplier,
                    final_multiplier,
                    fixed,
                    bonus,
                    defense,
                    resistance: res,
                    amplification: amp,
                    critical_rate: rate,
                    critical_damage: cd,
                },
                category_scale,
            ))
        }
    }

    #[inline]
    pub fn evaluate_adjusted(&self, p: &Panel, adj: Adjustment) -> Result<(Damage, Breakdown)> {
        let detail = self.factors(p, adj)?;
        let damage = detail.damage(self.def.shield, self.def.name)?;
        Ok((damage, detail))
    }
}

impl Breakdown {
    /// Ordinary skills and timed equipment damage use identical operations
    /// so a numerical backend can replay their factors in the same order.
    #[inline]
    pub(crate) fn damage(&self, shield: bool, label: &str) -> Result<Damage> {
        let detail = self;
        let amount = (detail.scaling * detail.multiplier + detail.fixed)
            * (1. + detail.bonus)
            * detail.amplification
            * detail.defense
            * detail.resistance
            * detail.final_multiplier;
        let damage = if shield {
            Damage {
                non_critical: 0.,
                critical: 0.,
                expectation: amount,
            }
        } else {
            Damage {
                non_critical: amount,
                critical: amount * (1. + detail.critical_damage),
                expectation: amount * (1. + detail.critical_rate * detail.critical_damage),
            }
        };
        for (key, x) in [
            ("expectation", damage.expectation),
            ("critical", damage.critical),
            ("non_critical", damage.non_critical),
        ] {
            finite("hit", key, x).map_err(|e| e.at(label))?;
        }
        Ok(damage)
    }
}

/// A declaration may name multiple skill indices. Bind it at the reaction read
/// so that, e.g., Sandrone's two direct stellar hits can share one DSL alias.
#[derive(Clone, Debug, PartialEq)]
pub enum Bound {
    Specific(crate::branches::Prepared),
    Catalog(crate::skills::Prepared),
}

impl Bound {
    #[cfg(feature = "numeric")]
    pub(crate) fn factors(&self, p: &Panel) -> Result<crate::numeric::Factors> {
        match self {
            Self::Specific(hit) => hit.factors(p),
            Self::Catalog(hit) => hit.factors(p),
        }
    }
    pub fn bind(input: &Input, skill: &crate::input::Skill, branch: &str) -> Result<Self> {
        Self::bind_with_infusion(input, skill, branch, None)
    }

    pub fn bind_with_infusion(
        input: &Input,
        skill: &crate::input::Skill,
        branch: &str,
        infusion: Option<Element>,
    ) -> Result<Self> {
        if crate::branches::supports(&input.character.name) {
            return Ok(Self::Specific(crate::branches::prepare(
                input, skill, branch, infusion,
            )?));
        }
        Ok(Self::Catalog(crate::skills::prepare(
            input, skill, branch, infusion,
        )?))
    }

    #[inline]
    pub fn calculate(&self, p: &Panel) -> Result<Damage> {
        Ok(match self {
            Self::Specific(hit) => hit.calculate(p)?,
            Self::Catalog(hit) => hit.calculate(p)?,
        })
    }

    pub fn describe(&self, p: &Panel, branch: &str, owner: &str) -> Result<serde_json::Value> {
        Ok(self.describe_with_damage(p, branch, owner)?.1)
    }

    pub(crate) fn describe_with_damage(
        &self,
        p: &Panel,
        branch: &str,
        owner: &str,
    ) -> Result<(Damage, serde_json::Value)> {
        use serde_json::json;
        let (name, element, kind, damage, mut detail) = match self {
            Self::Specific(hit) => {
                let (d, v) = hit.evaluate(p)?;
                (hit.name, hit.element, hit.kind, d, v)
            }
            Self::Catalog(hit) => {
                let (d, v) = hit.evaluate(p)?;
                (hit.name, hit.element, hit.kind, d, v)
            }
        };
        if kind == "heal" && p[TargetIncomingHealingBonus] != 0. {
            detail["incoming_healing_bonus"] = json!(p[TargetIncomingHealingBonus]);
        }
        Ok((
            damage,
            json!({"skill":name,"kind":kind,"element":element,(branch):damage,
            "detail":detail,"panel":p.describe(owner)}),
        ))
    }
}
