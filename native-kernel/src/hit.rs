use crate::{
    characters::SkillDef,
    error::finite,
    input::Input,
    panel::{elements, Panel, Stat::*},
    reaction::resistance,
    special::Damage,
    timeline::{amplification, Element, ManualReaction},
    Failure, Result,
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Branch {
    Normal,
    Vaporize,
    Melt,
    Aggravate,
    Spread,
}

#[derive(Serialize, Debug, Clone, Copy)]
pub struct Breakdown {
    pub scaling: f64,
    pub multiplier: f64,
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
    pub multiplier: f64,
}

impl Hit {
    pub fn prepare(input: &Input, def: SkillDef, branch: Branch) -> Result<Self> {
        use Element::*;
        let allowed = match branch {
            Branch::Normal => true,
            Branch::Melt => !def.shield && matches!(def.element, Pyro | Cryo),
            Branch::Vaporize => !def.shield && matches!(def.element, Pyro | Hydro),
            Branch::Aggravate => !def.shield && def.element == Electro,
            Branch::Spread => !def.shield && def.element == Dendro,
        };
        if !allowed {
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

    pub fn evaluate(self, p: &Panel) -> Result<(Damage, Breakdown)> {
        self.evaluate_with_cd(p, 0.)
    }

    pub fn evaluate_with_cd(self, p: &Panel, extra_cd: f64) -> Result<(Damage, Breakdown)> {
        self.evaluate_adjusted(
            p,
            Adjustment {
                critical_damage: extra_cd,
                ..Adjustment::default()
            },
        )
    }

    pub fn evaluate_adjusted(self, p: &Panel, adj: Adjustment) -> Result<(Damage, Breakdown)> {
        let d = self.def;
        let mut scaling = d.atk * p[ATK] + d.em * p[ReactionMastery] + adj.scaling;
        let (damage, detail) = if d.shield {
            let shield = (scaling + d.fixed) * (1. + p[ShieldStrength]);
            (
                Damage {
                    non_critical: 0.,
                    critical: 0.,
                    expectation: shield,
                },
                Breakdown {
                    scaling,
                    multiplier: 1.,
                    fixed: d.fixed,
                    bonus: p[ShieldStrength],
                    defense: 1.,
                    resistance: 1.,
                    amplification: 1.,
                    critical_rate: 0.,
                    critical_damage: 0.,
                },
            )
        } else {
            let (element_bonus, res_down) = elements(d.element);
            let category = match d.category {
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
                    other => {
                        return Err(Failure::unsupported("skill.category", format!("{other:?}")))
                    }
                }),
            };
            let (ratio, flat, cr, cdmg) =
                category.map_or((0., 0., 0., 0.), |(a, b, c, d)| (p[a], p[b], p[c], p[d]));
            scaling += ratio * p[ATK]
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
            let multiplier = 1. + p[IndependentBaseMultiplier] + adj.multiplier;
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
            let element_flat = match d.element {
                Element::Pyro => ExtraDmgPyro,
                Element::Cryo => ExtraDmgCryo,
                Element::Hydro => ExtraDmgHydro,
                Element::Electro => ExtraDmgElectro,
                Element::Dendro => ExtraDmgDendro,
                Element::Anemo => ExtraDmgAnemo,
                Element::Geo => ExtraDmgGeo,
                Element::Physical => ExtraDmgPhysical,
            };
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
            let amount = (scaling * multiplier + fixed) * (1. + bonus) * amp * defense * res;
            (
                Damage {
                    non_critical: amount,
                    critical: amount * (1. + cd),
                    expectation: amount * (1. + rate * cd),
                },
                Breakdown {
                    scaling,
                    multiplier,
                    fixed,
                    bonus,
                    defense,
                    resistance: res,
                    amplification: amp,
                    critical_rate: rate,
                    critical_damage: cd,
                },
            )
        };
        for (key, x) in [
            ("expectation", damage.expectation),
            ("critical", damage.critical),
            ("non_critical", damage.non_critical),
        ] {
            finite("hit", key, x).map_err(|e| e.at(d.name))?;
        }
        Ok((damage, detail))
    }
}

/// A declaration may name multiple skill indices. Bind it at the reaction read
/// so that, e.g., Sandrone's two direct stellar hits can share one DSL alias.
#[derive(Clone, Debug, PartialEq)]
pub enum Bound {
    Basic(Hit),
    Specific(crate::branches::Prepared),
}

impl Bound {
    pub fn bind(input: &Input, skill: &crate::input::Skill, branch: &str) -> Result<Self> {
        if crate::branches::supports(&input.character.name) {
            return Ok(Self::Specific(crate::branches::prepare(
                input, skill, branch,
            )?));
        }
        let def = crate::characters::resolve(&input.character, skill)?;
        let branch = match branch {
            "normal" => Branch::Normal,
            "melt" => Branch::Melt,
            "vaporize" => Branch::Vaporize,
            "spread" => Branch::Spread,
            "aggravate" => Branch::Aggravate,
            _ => return Err(Failure::unsupported("skill.reaction", branch)),
        };
        Ok(Self::Basic(Hit::prepare(input, def, branch)?))
    }

    pub fn calculate(&self, p: &Panel) -> Result<Damage> {
        Ok(match self {
            Self::Basic(hit) => hit.evaluate(p)?.0,
            Self::Specific(hit) => hit.calculate(p)?,
        })
    }

    pub fn describe(&self, p: &Panel, branch: &str, owner: &str) -> Result<serde_json::Value> {
        use serde_json::json;
        let (name, element, kind, damage, detail) = match self {
            Self::Basic(hit) => {
                let (d, v) = hit.evaluate(p)?;
                (
                    hit.def.name,
                    hit.def.element,
                    if hit.def.shield { "shield" } else { "damage" },
                    d,
                    json!(v),
                )
            }
            Self::Specific(hit) => {
                let (d, v) = hit.evaluate(p)?;
                (hit.name, hit.element, hit.kind, d, v)
            }
        };
        Ok(
            json!({"skill":name,"kind":kind,"element":element,(branch):damage,
            "detail":detail,"panel":p.describe(owner)}),
        )
    }
}
