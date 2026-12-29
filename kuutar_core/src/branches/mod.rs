//! Skill-specific healing and direct star/lunar damage. Skill selection and
//! talent levels are invariant. Conversions belong to each candidate panel.
use crate::{
    error::finite,
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    special::{direct_damage_with_base_addend, Damage, DirectKind, Modifiers},
    timeline::Element,
    Failure, Result,
};
use serde_json::{json, Value};

mod alyosha;
mod anastasya;
mod bounds;
mod danica;
mod healing;
mod lauma;
mod mitya;
mod mizuki;
mod odette;
mod ordinary;
mod qiqi;
mod sandrone;
mod stellar;
mod tables;
mod traveler;
mod valeriy;
mod vesna;
mod yae;

pub(crate) use danica::convert_from as convert_danica_from;
pub(crate) use mitya::polestar as mitya_polestar;

pub(crate) fn anastasya_mercy(level: usize) -> f64 {
    tables::ANASTASYA_S3[1][level]
}
pub(crate) fn danica_guard(level: usize) -> f64 {
    tables::DANICA_S3[5][level]
}
pub(crate) fn danica_clean(level: usize) -> f64 {
    tables::DANICA_S3[7][level]
}
pub(crate) fn traveler_glow(level: usize) -> f64 {
    traveler::GLOW[level]
}

pub(crate) fn mitya_stellar_ratio(kind: &str, c: &Character) -> f64 {
    match kind {
        "gradient" => tables::GRADIENT[c.skill1],
        "overflow" => tables::OVERFLOW[c.skill2],
        "detonation" => tables::DETONATION[c.skill2],
        "c4" => 3.,
        _ => unreachable!("Mitya stellar kind {kind}"),
    }
}

fn count(cfg: &Config<'_>, role: &str, key: &str, max: u8) -> Result<u8> {
    let value = cfg.number(key)?;
    if value.fract() != 0. || !(0.0..=f64::from(max)).contains(&value) {
        return Err(Failure::unsupported(
            format!("character.params.{role}.{key}"),
            value,
        ));
    }
    Ok(value as u8)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Conversion {
    Mizuki {
        enhanced: bool,
        c1: bool,
        c6: bool,
        e_bonus: f64,
    },
    Lauma {
        base: bool,
        skill: bool,
        seed_prayer: f64,
    },
    Sandrone {
        base: bool,
        mastery: bool,
    },
    Odette {
        mode: u8,
    },
    Traveler {
        mode: u8,
        mastery: bool,
    },
    Yae,
    Mitya,
    Alyosha,
    Vesna,
    Anastasya,
    Danica {
        guard: f64,
        ode: f64,
    },
}

impl Conversion {
    pub(crate) fn apply(&self, p: &mut Panel) {
        match self {
            Self::Mizuki {
                enhanced,
                c1,
                c6,
                e_bonus,
            } => mizuki::convert(p, *enhanced, *c1, *c6, *e_bonus),
            Self::Lauma {
                base,
                skill,
                seed_prayer,
            } => {
                p.add(
                    "Lauma.Burst",
                    BloomFamilyFlat,
                    p[ReactionMastery] * seed_prayer,
                );
                if *base {
                    p.add(
                        "Lauma.talent1_active",
                        EnhanceMoonbloomBase,
                        (p[ElementalMastery] * 0.000175).min(0.14),
                    );
                }
                if *skill {
                    p.add(
                        "Lauma.A4",
                        BonusElementalSkill,
                        (p[ElementalMastery] * 0.0004).min(0.32),
                    );
                }
            }
            Self::Sandrone { base, mastery } => sandrone::convert(p, *base, *mastery),
            Self::Odette { mode } => odette::convert(p, *mode),
            Self::Traveler { mode, mastery } => traveler::convert(p, *mode, *mastery),
            Self::Yae => p.add(
                "YaeMiko.A4",
                BonusElementalSkill,
                p[ReactionMastery] * 0.0015,
            ),
            Self::Mitya => p.add(
                "Mitya.stellar",
                StellarConductBaseBonus,
                (p[ReactionMastery] * 0.00028).clamp(0., 0.14),
            ),
            Self::Alyosha => p.add("Alyosha.A4", ElectroBonus, (0.35 * p[Recharge]).min(0.7)),
            Self::Vesna => p.add(
                "Vesna.stellar",
                StellarSwirlBaseBonus,
                (p[ATK] * 0.00007).min(0.14),
            ),
            Self::Anastasya => {
                let bonus = (p[ATK] * 0.00007).min(0.14);
                p.add("Anastasya.stellar", StellarConductBaseBonus, bonus);
                p.add("Anastasya.stellar", StellarSwirlBaseBonus, bonus);
            }
            Self::Danica { guard, ode } => danica::convert(p, *guard, *ode),
        }
    }
}

pub(crate) fn conversion(c: &Character) -> Result<Option<Conversion>> {
    Ok(match c.name.as_str() {
        "YumemizukiMizuki" => Some(mizuki::conversion(c)?),
        "Lauma" => Some(lauma::conversion(c)?),
        "Sandrone" => Some(sandrone::conversion(c)?),
        "Odette" => Some(Conversion::Odette {
            mode: odette::mode(c)?,
        }),
        "AetherCryo" | "LumineCryo" => Some(Conversion::Traveler {
            mode: traveler::mode(c)?,
            mastery: c.talent2(),
        }),
        "YaeMiko" if c.talent2() => Some(Conversion::Yae),
        "Mitya" => Some(Conversion::Mitya),
        "Alyosha" if c.talent2() => Some(Conversion::Alyosha),
        "Vesna" => Some(Conversion::Vesna),
        "Anastasya" => Some(Conversion::Anastasya),
        "Danica" => Some(danica::conversion(c)?),
        _ => None,
    })
}

pub(crate) fn supports(role: &str) -> bool {
    matches!(
        role,
        "Ifa"
            | "YumemizukiMizuki"
            | "Lauma"
            | "Sandrone"
            | "Odette"
            | "AetherCryo"
            | "LumineCryo"
            | "YaeMiko"
            | "Qiqi"
            | "Mitya"
            | "Alyosha"
            | "Valeriy"
            | "Vesna"
            | "Anastasya"
            | "Danica"
    )
}

pub(crate) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    match c.name.as_str() {
        "Ifa" => {
            let cfg = Config::read(
                &c.params,
                &c.name,
                "character.params",
                &["p3_active", "c4_active", "rescue_essentials"],
            )?;
            if c.talent2() && cfg.flag("p3_active")? {
                p.add("Ifa.p3_active", ElementalMastery, 80.);
            }
            if c.constellation >= 4 && cfg.flag("c4_active")? {
                p.add("Ifa.c4_active", ElementalMastery, 100.);
            }
            let rescue = cfg.number("rescue_essentials")? * 0.015;
            p.add("Ifa.rescue_essentials", EnhanceSwirl, rescue);
            p.add("Ifa.rescue_essentials", EnhanceElectroCharged, rescue);
        }
        "YumemizukiMizuki" => mizuki::passives(c, p)?,
        "Lauma" => lauma::passives(c, p)?,
        "Sandrone" => sandrone::passives(c, p)?,
        "Odette" => odette::passives(c, p)?,
        "AetherCryo" | "LumineCryo" => traveler::passives(c, p)?,
        "Qiqi" => qiqi::passives(c, p)?,
        "YaeMiko" => yae::passives(c, p)?,
        "Mitya" => mitya::passives(c, p)?,
        "Alyosha" => alyosha::passives(c, p)?,
        "Vesna" => vesna::passives(c, p)?,
        "Valeriy" => valeriy::passives(c, p)?,
        "Anastasya" => anastasya::passives(c, p)?,
        "Danica" => danica::passives(c, p)?,
        role => return Err(Failure::unsupported("character.rules", role)),
    }
    Ok(())
}

// The legacy DSL also exposes these two characters' active direct hits
// through .normal. This alias is specific to saved scripts.
pub(crate) fn dsl_branch<'a>(c: &Character, token: &str, branch: &'a str) -> &'a str {
    match (c.name.as_str(), branch) {
        ("Mitya", "normal") if index("Mitya", token, "direct_stellarconduct").is_some() => {
            "direct_stellarconduct"
        }
        ("Vesna", "normal")
            if c.params["Vesna"]["radiance"] == true && vesna::index(token).is_some() =>
        {
            "direct_stellarswirl"
        }
        _ => branch,
    }
}

pub(crate) fn index(role: &str, token: &str, branch: &str) -> Option<usize> {
    Some(match (role, token, branch) {
        ("Ifa", "EHeal", "normal") => 8,
        ("YumemizukiMizuki", "QHeal", "normal") => 12,
        ("YumemizukiMizuki", "C4ExtraHeal", "normal") => 13,
        ("YumemizukiMizuki", "TalentStellarSwirl", "direct_stellarswirl") => 14,
        ("YumemizukiMizuki", "C1StellarSwirl", "direct_stellarswirl") => 15,
        ("Lauma", "SkillHold2", "direct_moonbloom") => 9,
        ("Lauma", "C6Sanctuary", "direct_moonbloom") => 10,
        ("Sandrone", _, "direct_stellarconduct" | "direct_stellarswirl") => {
            return sandrone::index(token, branch)
        }
        ("Odette", _, "direct_stellarconduct" | "direct_stellarswirl") => {
            return odette::index(token, branch)
        }
        ("AetherCryo" | "LumineCryo", _, "direct_stellarconduct" | "direct_stellarswirl") => {
            return traveler::index(token, branch)
        }
        ("Qiqi", "EHeal1", "normal") => 13,
        ("Qiqi", "EHeal2", "normal") => 14,
        ("Qiqi", "QHeal1", "normal") => 18,
        ("Qiqi", "QStellar", "direct_stellarconduct") => 19,
        ("YaeMiko", "A1LightningStellar", "direct_stellarconduct") => 14,
        ("YaeMiko", "A4LightningStellar", "direct_stellarconduct") => 16,
        ("Mitya", "GradientStellar", "direct_stellarconduct") => 8,
        ("Mitya", "OverflowStellar", "direct_stellarconduct") => 12,
        ("Mitya", "DetonationStellar", "direct_stellarconduct") => 13,
        ("Mitya", "C4Stellar", "direct_stellarconduct") => 15,
        ("Alyosha", "QTugarinHeal", "normal") => 13,
        ("Alyosha", "C4TugarinHeal", "normal") => 14,
        ("Vesna", _, "direct_stellarswirl") => return vesna::index(token),
        ("Anastasya", _, "direct_stellarswirl" | "direct_stellarconduct") => {
            return anastasya::index(token)
        }
        ("Danica", _, "direct_stellarconduct") => return danica::index(token),
        _ => return ordinary::index(role, token, branch),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Prepared {
    pub(crate) name: &'static str,
    pub(crate) element: Element,
    pub(crate) kind: &'static str,
    formula: Formula,
}

#[derive(Clone, Debug, PartialEq)]
enum Formula {
    Ordinary {
        hit: crate::hit::Hit,
        adjustment: crate::hit::Adjustment,
        fixed_atk_ratio: f64,
    },
    Heal {
        stat: crate::panel::Stat,
        ratio: f64,
        fixed: f64,
    },
    Moonbloom {
        ratio: f64,
        prayer: f64,
        target_res: f64,
    },
    Stellar(stellar::Strike),
}

/// Decide the active branch from the same role data used for binding.
/// A disabled hit will still return its original condition error on bind.
pub(crate) fn preview(c: &Character, index: usize) -> Result<Option<&'static str>> {
    use stellar::Reaction::{Conduct, Swirl};
    Ok(match (c.name.as_str(), index) {
        ("YumemizukiMizuki", 14 | 15) => Some(Swirl.branch()),
        ("Lauma", 9 | 10) => Some("direct_moonbloom"),
        ("Sandrone", i) => sandrone::preview(i),
        ("Odette", i) => odette::preview(i),
        ("AetherCryo" | "LumineCryo", 13) => Some(Conduct.branch()),
        ("AetherCryo" | "LumineCryo", 14) => Some(Swirl.branch()),
        ("AetherCryo" | "LumineCryo", 15 | 16) => match traveler::mode(c)? {
            1 => Some(Conduct.branch()),
            2 => Some(Swirl.branch()),
            _ => None,
        },
        ("Qiqi", 19) | ("Mitya", 8 | 12 | 13 | 15) | ("YaeMiko", 14 | 16) => Some(Conduct.branch()),
        ("Vesna", i) => vesna::preview(c, i)?,
        ("Anastasya", i) => anastasya::preview(c, i)?,
        ("Danica", i) => danica::preview(i),
        _ => None,
    })
}

pub(crate) fn prepare(
    input: &Input,
    skill: &Skill,
    branch: &str,
    infusion: Option<Element>,
) -> Result<Prepared> {
    let c = &input.character;
    match (c.name.as_str(), branch) {
        ("Ifa", "normal") if skill.index == 8 => healing::prepare(c, skill),
        ("YumemizukiMizuki", "normal") if matches!(skill.index, 12 | 13) => {
            healing::prepare(c, skill)
        }
        ("YumemizukiMizuki", "direct_stellarswirl") => mizuki::prepare(input, skill),
        ("Lauma", "direct_moonbloom") => lauma::prepare(input, skill),
        ("Sandrone", "direct_stellarconduct" | "direct_stellarswirl") => {
            sandrone::prepare(input, skill, branch)
        }
        ("Odette", "direct_stellarconduct" | "direct_stellarswirl") => {
            odette::prepare(input, skill, branch)
        }
        ("AetherCryo" | "LumineCryo", "direct_stellarconduct" | "direct_stellarswirl") => {
            traveler::prepare(input, skill, branch)
        }
        ("Qiqi", "normal") if matches!(skill.index, 13 | 14 | 18) => qiqi::heal(c, skill),
        ("Qiqi", "direct_stellarconduct") => qiqi::prepare(input, skill, branch),
        ("YaeMiko", "direct_stellarconduct") => yae::prepare(input, skill, branch),
        ("Mitya", "direct_stellarconduct") => mitya::prepare(input, skill, branch),
        ("Alyosha", "normal") if matches!(skill.index, 13 | 14) => alyosha::heal(c, skill),
        ("Vesna", "direct_stellarswirl") => vesna::prepare(input, skill, branch),
        ("Anastasya", "direct_stellarswirl" | "direct_stellarconduct") => {
            anastasya::prepare(input, skill, branch)
        }
        ("Danica", "direct_stellarconduct") => danica::prepare(input, skill, branch),
        _ => ordinary::prepare(input, skill, branch, infusion),
    }
}

impl Prepared {
    #[cfg(feature = "numeric")]
    pub(crate) fn factors(&self, p: &Panel) -> Result<crate::numeric::Factors> {
        use crate::numeric::Factors;
        match self.formula {
            Formula::Ordinary {
                hit,
                mut adjustment,
                fixed_atk_ratio,
            } if !hit.def.shield => {
                adjustment.flat += fixed_atk_ratio * p[ATK];
                Ok(Factors::Ordinary(hit.factors(p, adjustment)?))
            }
            Formula::Stellar(strike) => {
                let (kind, stats, resistance) = strike.terms(p);
                Ok(Factors::Special {
                    base: p[strike.stat] * strike.ratio,
                    coefficient: kind.coefficient(),
                    addend: p[ATK] * strike.base_atk_ratio,
                    stats,
                    resistance,
                })
            }
            _ => Err(Failure::unsupported("numeric.hit", self.name)),
        }
    }

    pub(crate) fn ordinary_parts(&self) -> (crate::hit::Hit, crate::hit::Adjustment, f64) {
        let Formula::Ordinary { hit, adjustment, fixed_atk_ratio } = self.formula else {
            unreachable!("ordinary damage binding")
        };
        (hit, adjustment, fixed_atk_ratio)
    }

    /// Talent coefficients without the live field's independent multiplier.
    pub(crate) fn team_ratios(&self) -> [f64; 4] {
        match &self.formula {
            Formula::Ordinary { hit, .. } => [hit.def.atk, 0., 0., hit.def.em],
            Formula::Stellar(s) if s.stat == crate::panel::Stat::ReactionMastery => {
                [0., 0., 0., s.ratio]
            }
            Formula::Stellar(s) => [s.ratio, 0., 0., 0.],
            _ => unreachable!("for_team rejects non-damage contacts"),
        }
    }

    /// Rebind this copy to one resolved contact. Split only talent scaling.
    /// Per-hit additions remain intact, including reaction and support flats.
    pub(crate) fn for_team(
        &mut self,
        input: &Input,
        element: Element,
        branch: &str,
        ratio: Option<f64>,
        share: f64,
        coefficient: f64,
    ) -> Result<()> {
        match &mut self.formula {
            Formula::Ordinary { hit, .. } => {
                let mut def = hit.def;
                def.element = element;
                def.atk = ratio.unwrap_or(def.atk) * share;
                def.em *= share;
                def.fixed *= share;
                *hit = crate::hit::Hit::prepare(input, def, crate::hit::Branch::parse(branch)?)?;
            }
            Formula::Stellar(strike) => {
                if strike.independent == stellar::Independent::OdetteA4 {
                    strike.independent = stellar::Independent::OdetteTeam;
                }
                if branch != strike.reaction.branch() {
                    return Err(Failure::unsupported(
                        "skill.branch",
                        format!("{}.{branch}", self.name),
                    ));
                }
                match strike.reaction {
                    stellar::Reaction::Conduct => {
                        if !matches!(element, Element::Cryo | Element::Electro) {
                            return Err(Failure::unsupported(
                                "skill.element",
                                format!("{}.{element:?}", self.name),
                            ));
                        }
                        strike.conduct_coefficient = Some(coefficient);
                    }
                    stellar::Reaction::Swirl => strike.swirl_coefficient = coefficient,
                }
                strike.element = element;
                strike.target_res = input.resistance(element);
                strike.ratio = ratio.unwrap_or(strike.ratio) * share;
            }
            _ => return Err(Failure::unsupported("team.skill", self.name)),
        }
        self.element = element;
        Ok(())
    }

    pub(crate) fn evaluate(&self, p: &Panel) -> Result<(Damage, Value)> {
        let mut detail = Value::Null;
        let d = self.compute(p, Some(&mut detail))?;
        Ok((d, detail))
    }

    pub(crate) fn calculate(&self, p: &Panel) -> Result<Damage> {
        self.compute(p, None)
    }

    fn moonbloom_modifiers(&self, p:&Panel, prayer:f64) -> Modifiers {
                let (cr, cd) = p.attack_crit(self.element);
                Modifiers {
                    mastery: p[ReactionMastery],
                    base_bonus: p[EnhanceMoonbloomBase],
                    reaction_bonus: p[EnhanceMoonReaction] + p[EnhanceMoonbloom],
                    multiplier: 1. + p[MoonReactionDamageMultiplier],
                    flat: p[ReactionMastery] * prayer + p[ExtraDmgMoonbloom] + p[ExtraDmgMoonReaction],
                    elevation: p[ElevateMoonbloom],
                    critical_rate: cr + p[CriticalMoonReaction] + p[CriticalMoonbloom],
                    critical_damage: cd
                        + p[CriticalDamageMoonReaction]
                        + p[CriticalDamageMoonbloom],
                }
    }

    fn compute(&self, p: &Panel, detail: Option<&mut Value>) -> Result<Damage> {
        let d = match self.formula {
            Formula::Ordinary {
                hit,
                mut adjustment,
                fixed_atk_ratio,
            } => {
                adjustment.flat += fixed_atk_ratio * p[ATK];
                let (damage, breakdown) = hit.evaluate_adjusted(p, adjustment)?;
                if let Some(out) = detail {
                    *out = json!(breakdown);
                }
                return Ok(damage);
            }
            Formula::Stellar(strike) => strike.compute(p, detail),
            Formula::Heal { stat, ratio, fixed } => {
                let scaling = p[stat] * ratio;
                let bonus = p[HealingBonus] + p[TargetIncomingHealingBonus];
                let amount = (scaling + fixed) * (1. + bonus);
                if let Some(out) = detail {
                    *out = json!({"stat":stat,"value":p[stat],"ratio":ratio,"scaling":scaling,"fixed":fixed,"bonus":bonus});
                }
                Damage {
                    non_critical: amount,
                    critical: amount,
                    expectation: amount,
                }
            }
            Formula::Moonbloom {
                ratio,
                prayer,
                target_res,
            } => {
                let stats = self.moonbloom_modifiers(p, prayer);
                let mut trace = detail;
                let damage = direct(
                    DirectKind::LunarBloom,
                    p[ReactionMastery],
                    ratio,
                    0.,
                    stats,
                    target_res - p[ResMinusBase] - p[ResMinusDendro],
                    1. + p[FinalDamageMultiplier],
                    trace.as_deref_mut(),
                );
                if let Some(out) = trace {
                    out["prayer_ratio"] = json!(prayer);
                }
                damage
            }
        };
        for (key, x) in [
            ("expectation", d.expectation),
            ("critical", d.critical),
            ("non_critical", d.non_critical),
        ] {
            finite("hit", key, x).map_err(|e| e.at(self.name))?;
        }
        Ok(d)
    }
}

fn direct(
    kind: DirectKind,
    stat: f64,
    ratio: f64,
    addend: f64,
    stats: Modifiers,
    res: f64,
    final_multiplier: f64,
    detail: Option<&mut Value>,
) -> Damage {
    let scaling = stat * ratio;
    if let Some(out) = detail {
        *out = json!({"stat":stat,"ratio":ratio,"scaling":scaling,"coefficient":kind.coefficient(),"base_addend":addend,
            "mastery":stats.mastery,"base_bonus":stats.base_bonus,"reaction_bonus":stats.reaction_bonus,
            "mastery_bonus":6.*stats.mastery/(2000.+stats.mastery),"flat":stats.flat,
            "multiplier":stats.multiplier,"elevation":stats.elevation,"final_multiplier":final_multiplier,
            "critical_rate":stats.critical_rate.clamp(0.,1.),"critical_damage":stats.critical_damage,
            "raw_resistance":res,"resistance":crate::reaction::resistance(res)});
    }
    direct_damage_with_base_addend(kind, scaling, addend, stats, res, final_multiplier)
}
