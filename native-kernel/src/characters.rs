use crate::{
    input::{Character, Config, Skill},
    panel::{
        Panel,
        Stat::{self, *},
    },
    talents,
    timeline::Element::{self, *},
    Failure, Result,
};

fn mavuika(c: &Character) -> Result<Config<'_>> {
    Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "talent1_rate",
            "talent2_rate",
            "fighting_spirit",
            "c1_rate",
            "c2_rate",
            "c2_def_minus_rate",
            "c6_def_minus_rate",
        ],
    )
}

pub fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let name = c.name.as_str();
    if crate::branches::supports(name) {
        return crate::branches::passives(c, p);
    }
    let mut add = |stat, amount| p.add(name, stat, amount);
    match name {
        "Amber" => {
            let cfg = Config::read(&c.params, name, "character.params", &["c6_active"])?;
            if c.talent1() {
                add(CriticalElementalBurst, 0.1);
            }
            if c.constellation >= 6 && cfg.flag("c6_active")? {
                add(ATKPercentage, 0.15);
            }
        }
        "Citlali" => {
            let cfg = Config::read(
                &c.params,
                name,
                "character.params",
                &["talent1_rate", "c6_stack"],
            )?;
            if c.talent1() {
                let down =
                    cfg.number("talent1_rate")? * if c.constellation >= 2 { 0.4 } else { 0.2 };
                add(ResMinusPyro, down);
                add(ResMinusHydro, down);
            }
            if c.constellation >= 2 {
                add(ElementalMastery, 125.);
            }
            if c.constellation >= 6 {
                add(BonusBase, 0.025 * cfg.number("c6_stack")?);
            }
        }
        "Mavuika" => {
            let cfg = mavuika(c)?;
            if c.talent1() {
                add(ATKPercentage, 0.3 * cfg.number("talent1_rate")?);
            }
            if c.talent2() {
                let bonus = (0.002 * cfg.number("fighting_spirit")?).min(0.4);
                add(BonusBase, bonus * cfg.number("talent2_rate")?);
                if c.constellation >= 4 {
                    add(BonusBase, 0.1);
                }
            }
            if c.constellation >= 1 {
                add(ATKPercentage, 0.4 * cfg.number("c1_rate")?);
            }
            if c.constellation >= 2 {
                add(ATKBase, 200. * cfg.number("c2_rate")?);
                add(DefMinus, 0.2 * cfg.number("c2_def_minus_rate")?);
            }
            if c.constellation >= 6 {
                add(DefMinus, 0.2 * cfg.number("c6_def_minus_rate")?);
            }
        }
        "Kaeya" if c.params == "NoConfig" => (),
        "Xiangling" if c.params == "NoConfig" => (),
        _ => return Err(Failure::unsupported("character.rules", name)),
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkillDef {
    pub name: &'static str,
    pub element: Element,
    pub category: Stat,
    pub atk: f64,
    pub em: f64,
    pub fixed: f64,
    pub shield: bool,
}

// The skill index is part of the existing save format. Keep the DSL name
// beside the index, the actual element and the scaling table.
type Coefficient = &'static [f64; 15];
type Row = (&'static str, Element, Stat, Coefficient);

fn table(name: &str) -> Result<&'static [Row]> {
    Ok(match name {
        "Xiangling" => {
            use talents::xiangling::*;
            &[
                ("Normal1", Physical, BonusNormalAttack, &NORMAL_DMG1),
                ("Normal2", Physical, BonusNormalAttack, &NORMAL_DMG2),
                ("Normal31", Physical, BonusNormalAttack, &NORMAL_DMG31),
                ("Normal32", Physical, BonusNormalAttack, &NORMAL_DMG32),
                ("Normal3", Physical, BonusNormalAttack, &NORMAL_DMG31),
                ("Normal4", Physical, BonusNormalAttack, &NORMAL_DMG4),
                ("Normal4Times4", Physical, BonusNormalAttack, &NORMAL_DMG4),
                ("Normal5", Physical, BonusNormalAttack, &NORMAL_DMG5),
                ("Charged", Physical, BonusChargedAttack, &CHARGED_DMG1),
                ("Plunging1", Physical, BonusPlungingAttack, &PLUNGING_DMG1),
                ("Plunging2", Physical, BonusPlungingAttack, &PLUNGING_DMG2),
                ("Plunging3", Physical, BonusPlungingAttack, &PLUNGING_DMG3),
                ("E1", Pyro, BonusElementalSkill, &ELEMENTAL_SKILL_DMG1),
                ("Q1", Pyro, BonusElementalBurst, &ELEMENTAL_BURST_DMG1),
                ("Q2", Pyro, BonusElementalBurst, &ELEMENTAL_BURST_DMG2),
                ("Q3", Pyro, BonusElementalBurst, &ELEMENTAL_BURST_DMG3),
                ("Q4", Pyro, BonusElementalBurst, &ELEMENTAL_BURST_DMG4),
            ]
        }
        "Citlali" => {
            use talents::citlali::*;
            &[
                ("Normal1", Cryo, BonusNormalAttack, &NORMAL_DMG1),
                ("Normal2", Cryo, BonusNormalAttack, &NORMAL_DMG2),
                ("Normal3", Cryo, BonusNormalAttack, &NORMAL_DMG3),
                ("Charged", Cryo, BonusChargedAttack, &CHARGED_DMG),
                ("Plunging1", Cryo, BonusPlungingAttack, &PLUNGING_DMG1),
                ("Plunging2", Cryo, BonusPlungingAttack, &PLUNGING_DMG2),
                ("Plunging3", Cryo, BonusPlungingAttack, &PLUNGING_DMG3),
                ("EShield", Cryo, BonusElementalSkill, &E_SHIELD),
                ("E1", Cryo, BonusElementalSkill, &E_DMG1),
                ("E2", Cryo, BonusElementalSkill, &E_DMG2),
                ("Q1", Cryo, BonusElementalBurst, &Q_DMG1),
                ("Q2", Cryo, BonusElementalBurst, &Q_DMG2),
            ]
        }
        "Amber" => {
            use talents::amber::*;
            &[
                ("Normal1", Physical, BonusNormalAttack, &NORMAL_DMG1),
                ("Normal2", Physical, BonusNormalAttack, &NORMAL_DMG2),
                ("Normal3", Physical, BonusNormalAttack, &NORMAL_DMG3),
                ("Normal4", Physical, BonusNormalAttack, &NORMAL_DMG4),
                ("Normal5", Physical, BonusNormalAttack, &NORMAL_DMG5),
                ("Charged1", Physical, BonusChargedAttack, &CHARGED_DMG1),
                ("Charged2", Pyro, BonusChargedAttack, &CHARGED_DMG2),
                ("Plunging1", Physical, BonusPlungingAttack, &PLUNGING_DMG1),
                ("Plunging2", Physical, BonusPlungingAttack, &PLUNGING_DMG2),
                ("Plunging3", Physical, BonusPlungingAttack, &PLUNGING_DMG3),
                ("E1", Pyro, BonusElementalSkill, &ELEMENTAL_SKILL_DMG1),
                ("Q1", Pyro, BonusElementalBurst, &ELEMENTAL_BURST_DMG1),
                ("Q2", Pyro, BonusElementalBurst, &ELEMENTAL_BURST_DMG2),
            ]
        }
        "Kaeya" => {
            use talents::kaeya::*;
            &[
                ("Normal1", Physical, BonusNormalAttack, &NORMAL_DMG1),
                ("Normal2", Physical, BonusNormalAttack, &NORMAL_DMG2),
                ("Normal3", Physical, BonusNormalAttack, &NORMAL_DMG3),
                ("Normal4", Physical, BonusNormalAttack, &NORMAL_DMG4),
                ("Normal5", Physical, BonusNormalAttack, &NORMAL_DMG5),
                ("Charged11", Physical, BonusChargedAttack, &CHARGED_DMG11),
                ("Charged12", Physical, BonusChargedAttack, &CHARGED_DMG12),
                ("Plunging1", Physical, BonusPlungingAttack, &PLUNGING_DMG1),
                ("Plunging2", Physical, BonusPlungingAttack, &PLUNGING_DMG2),
                ("Plunging3", Physical, BonusPlungingAttack, &PLUNGING_DMG3),
                ("E1", Cryo, BonusElementalSkill, &ELEMENTAL_SKILL_DMG1),
                ("Q1", Cryo, BonusElementalBurst, &ELEMENTAL_BURST_DMG1),
            ]
        }
        "Mavuika" => {
            use talents::mavuika::*;
            &[
                ("Normal1", Physical, BonusNormalAttack, &NORMAL_DMG1),
                ("Normal2", Physical, BonusNormalAttack, &NORMAL_DMG2),
                ("Normal3", Physical, BonusNormalAttack, &NORMAL_DMG3),
                ("Normal4", Physical, BonusNormalAttack, &NORMAL_DMG4),
                ("Charged", Physical, BonusChargedAttack, &CHARGED_DMG),
                ("Plunging1", Physical, BonusPlungingAttack, &PLUNGING_DMG1),
                ("Plunging2", Physical, BonusPlungingAttack, &PLUNGING_DMG2),
                ("Plunging3", Physical, BonusPlungingAttack, &PLUNGING_DMG3),
                ("E1", Pyro, BonusElementalSkill, &E_DMG1),
                ("E2", Pyro, BonusElementalSkill, &E_DMG2),
                ("ENormal1", Pyro, BonusNormalAttack, &E_DMG_NORMAL_1),
                ("ENormal2", Pyro, BonusNormalAttack, &E_DMG_NORMAL_2),
                ("ENormal3", Pyro, BonusNormalAttack, &E_DMG_NORMAL_3),
                ("ENormal4", Pyro, BonusNormalAttack, &E_DMG_NORMAL_4),
                ("ENormal5", Pyro, BonusNormalAttack, &E_DMG_NORMAL_5),
                ("ENormal6", Pyro, BonusNormalAttack, &E_DMG_NORMAL_6),
                ("ECharged1", Pyro, BonusChargedAttack, &E_DMG_CHARGED_1),
                ("ECharged2", Pyro, BonusChargedAttack, &E_DMG_CHARGED_2),
                ("EPlunging", Pyro, BonusPlungingAttack, &E_DMG_PLUNGING),
                ("Q1", Pyro, BonusElementalBurst, &Q_DMG1),
            ]
        }
        _ => return Err(Failure::unsupported("character.name", name)),
    })
}

pub fn index(role: &str, skill: &str) -> Result<usize> {
    table(role)?
        .iter()
        .position(|row| row.0 == skill)
        .ok_or_else(|| Failure::unsupported("skill", format!("{role}.{skill}")))
}

pub fn resolve(c: &Character, skill: &Skill) -> Result<SkillDef> {
    let &(name, element, category, table) = table(&c.name)?
        .get(skill.index)
        .ok_or_else(|| Failure::unsupported("skill.index", skill.index))?;
    let level = if name.starts_with('E') {
        c.skill2
    } else if name.starts_with('Q') {
        c.skill3
    } else {
        c.skill1
    };
    let mut def = SkillDef {
        name,
        element,
        category,
        atk: table[level],
        em: 0.,
        fixed: 0.,
        shield: false,
    };
    let config = &skill.config;
    let has_config = config != "NoConfig";
    match c.name.as_str() {
        "Amber" if has_config => {
            let cfg = Config::read(config, &c.name, "skill.config", &["manual_detonation"])?;
            if cfg.flag("manual_detonation")? && name == "E1" && c.constellation >= 2 {
                return Err(Failure::unsupported(
                    "skill.config.Amber.manual_detonation",
                    true,
                ));
            }
        }
        "Mavuika" => {
            use talents::mavuika::*;
            let after = has_config
                && Config::read(config, &c.name, "skill.config", &["after_q"])?.flag("after_q")?;
            let cfg = mavuika(c)?;
            if name == "Normal2" {
                def.atk *= 2.;
            }
            if name == "Normal3" {
                def.atk *= 3.;
            }
            let bonus = match skill.index {
                10..=15 => Some((0.6, Q_BONUS2[c.skill3])),
                16..=17 => Some((0.9, Q_BONUS3[c.skill3])),
                19 => Some((1.2, Q_BONUS1[c.skill3])),
                _ => None,
            };
            if let Some((c2, ratio)) = bonus {
                if c.constellation >= 2 {
                    def.atk += c2 * cfg.number("c2_rate")?;
                }
                if after {
                    def.atk += ratio * cfg.number("fighting_spirit")?;
                }
            }
        }
        _ if has_config => return Err(Failure::unsupported("skill.config", config)),
        "Xiangling" if name == "Normal3" => def.atk += talents::xiangling::NORMAL_DMG32[level],
        "Xiangling" if name == "Normal4Times4" => def.atk *= 4.,
        "Citlali" => match name {
            "EShield" => {
                def.shield = true;
                def.atk = 0.;
                def.em = table[level];
                def.fixed = talents::citlali::E_SHIELD_FIXED[level];
            }
            "E2" if c.talent2() => def.em = 0.9,
            "Q1" if c.talent2() => def.em = 12.,
            _ => (),
        },
        _ => (),
    }
    Ok(def)
}

pub enum Conversion {
    Mona,
    Raiden,
}

pub fn conversion(c: &Character) -> Result<Option<Conversion>> {
    Ok(match c.name.as_str() {
        "Mona" if c.talent2() => Some(Conversion::Mona),
        "RaidenShogun" if c.talent2() => Some(Conversion::Raiden),
        _ => None,
    })
}

impl Conversion {
    pub fn apply(&self, p: &mut Panel) {
        match self {
            Self::Mona => p.add("Mona", HydroBonus, 0.2 * p[Recharge]),
            Self::Raiden => p.add(
                "RaidenShogun",
                ElectroBonus,
                0.4 * (p[Recharge] - 1.).max(0.),
            ),
        }
    }
}
