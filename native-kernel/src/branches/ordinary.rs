use super::{
    anastasya, danica, lauma, mitya, sandrone, tables, traveler, valeriy, vesna, yae, Formula,
    Prepared,
};
use crate::{
    characters::SkillDef,
    hit::{Branch, Hit},
    input::{Character, Input, Skill},
    panel::Stat,
    timeline::Element,
    Failure, Result,
};

#[derive(Clone, Copy)]
pub(super) enum Talent {
    Normal,
    Skill,
    Burst,
}
pub(super) struct Row(
    pub usize,
    pub &'static str,
    pub Element,
    pub Stat,
    pub Talent,
    pub [f64; 15],
);

fn reaction(branch: &str) -> Option<Branch> {
    match branch {
        "normal" => Some(Branch::Normal),
        "vaporize" => Some(Branch::Vaporize),
        "melt" => Some(Branch::Melt),
        "aggravate" => Some(Branch::Aggravate),
        "spread" => Some(Branch::Spread),
        _ => None,
    }
}

pub(super) fn index(role: &str, token: &str, branch: &str) -> Option<usize> {
    reaction(branch)?;
    tables::ordinary(role)
        .iter()
        .find(|row| row.1 == token)
        .map(|row| row.0)
}

pub(super) fn definition(c: &Character, index: usize) -> Result<SkillDef> {
    let &Row(_, name, element, category, talent, ref table) = tables::ordinary(&c.name)
        .iter()
        .find(|row| row.0 == index)
        .ok_or_else(|| Failure::unsupported("skill.index", format!("{}[{index}]", c.name)))?;
    let level = match talent {
        Talent::Normal => c.skill1,
        Talent::Skill => c.skill2,
        Talent::Burst => c.skill3,
    };
    Ok(SkillDef {
        name,
        element,
        category,
        atk: table[level],
        em: 0.,
        fixed: 0.,
        shield: false,
    })
}

pub(super) fn prepare(
    input: &Input,
    skill: &Skill,
    branch: &str,
    infusion: Option<Element>,
) -> Result<Prepared> {
    let c = &input.character;
    let reaction = reaction(branch).ok_or_else(|| Failure::unsupported("skill.branch", branch))?;
    let mut def = definition(c, skill.index)?;
    let mut adjustment = crate::hit::Adjustment::default();
    let mut fixed_atk_ratio = 0.;
    match c.name.as_str() {
        "Lauma" => {
            lauma::grass_count(skill)?;
        }
        "Sandrone" => adjustment.critical_damage = sandrone::ordinary(c, skill, &mut def.atk)?,
        "AetherCryo" | "LumineCryo" => fixed_atk_ratio = traveler::ordinary(c, skill, &mut def)?,
        "YaeMiko" => {
            let active = yae::burst_active(skill)?;
            if c.constellation >= 4 && active && matches!(skill.index, 11 | 12) {
                adjustment.bonus = 1.;
            }
            if c.constellation >= 6 && matches!(skill.index, 7..=10 | 15) {
                adjustment.def_penetration = 0.6;
            }
            if skill.index == 13 && !c.talent1() || skill.index == 15 && !c.talent2() {
                return Err(Failure::new(
                    "input",
                    "character.level",
                    "lightning talent locked",
                ));
            }
        }
        _ if skill.config != "NoConfig" => {
            return Err(Failure::unsupported("skill.config", &skill.config))
        }
        "Mitya" => mitya::ordinary(c, skill, &mut def)?,
        "Vesna" => vesna::ordinary(c, skill, &mut def)?,
        "Valeriy" => fixed_atk_ratio = valeriy::ordinary(c, skill, &mut def, &mut adjustment)?,
        "Anastasya" => anastasya::ordinary(c, skill, &mut def)?,
        "Danica" => danica::ordinary(c, skill, &mut def)?,
        "YumemizukiMizuki" => match skill.index {
            9 if c.constellation < 1 => {
                return Err(Failure::new(
                    "input",
                    "character.constellation",
                    "C1Extra requires C1",
                ))
            }
            9 | 16 => def.em = 10.,
            _ => (),
        },
        _ => (),
    }
    def.infuse(infusion);
    let hit = Hit::prepare(input, def, reaction)?;
    Ok(Prepared {
        name: def.name,
        element: def.element,
        kind: if def.shield { "shield" } else { "damage" },
        formula: Formula::Ordinary {
            hit,
            adjustment,
            fixed_atk_ratio,
        },
    })
}
