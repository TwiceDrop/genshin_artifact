use super::{
    count,
    stellar::{Independent, Reaction::Conduct, Strike},
    tables::{DANICA_S2 as E, DANICA_S3 as Q},
    Conversion, Prepared,
};
use crate::{
    characters::SkillDef,
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

struct Form {
    mode: u8,
    radiance: bool,
    ode: u8,
    burst: bool,
    cleaning: u8,
    order: bool,
}

fn form(c: &Character) -> Result<Form> {
    let cfg = Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "form",
            "radiance",
            "ode",
            "burst_active",
            "cleaning_stacks",
            "order",
        ],
    )?;
    let radiance = cfg.flag("radiance")?;
    Ok(Form {
        mode: count(&cfg, &c.name, "form", 2)?,
        radiance,
        ode: count(&cfg, &c.name, "ode", 10)?,
        burst: cfg.flag("burst_active")? && radiance,
        cleaning: count(&cfg, &c.name, "cleaning_stacks", 3)?,
        order: cfg.flag("order")? && c.constellation >= 2,
    })
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let state = form(c)?;
    if state.mode != 0 {
        if c.talent1() {
            p.add(
                "Danica.A1",
                ResMinusElectro,
                if state.radiance { 0.3 } else { 0.15 },
            );
            if state.radiance {
                p.add("Danica.A1", ResMinusCryo, 0.3);
            }
        }
        if c.talent2() {
            if state.mode == 1 {
                p.add("Danica.A4", ATKPercentage, 0.2);
            } else {
                p.add(
                    "Danica.A4",
                    SpeedNormalAttack,
                    0.2 * f64::from(state.cleaning),
                );
            }
        }
        if c.constellation >= 6 {
            p.add("Danica.C6", StellarConductElevation, 0.15);
        }
    }
    Ok(())
}

pub(super) fn conversion(c: &Character) -> Result<Conversion> {
    let s = form(c)?;
    let guard = if s.mode == 1 && s.burst {
        super::danica_guard(c.skill3) * if c.constellation >= 1 { 2. } else { 1. }
    } else {
        0.
    };
    let ode = if c.constellation < 2 || s.ode == 0 {
        0.
    } else if s.mode == 2 && s.ode >= 2 {
        5.
    } else {
        0.8
    };
    Ok(Conversion::Danica { guard, ode })
}

pub(super) fn convert(p: &mut Panel, guard: f64, ode: f64) {
    convert_from(p, guard, ode, p[ATKFromSecondaryConversion]);
}

pub(crate) fn convert_from(p: &mut Panel, guard: f64, ode: f64, secondary: f64) {
    let added = (p[ATK] - secondary).min(4000.) * guard;
    let atk = p[ATK] + added;
    p.add("Danica.GuardBurst", ATKFromSecondaryConversion, added);
    p.add(
        "Danica.stellar",
        StellarConductBaseBonus,
        (atk * 0.00007).min(0.14),
    );
    p.add("Danica.C2", StellarConductFlat, atk * ode);
}

fn active(c: &Character, skill: &Skill) -> Result<Form> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    let s = form(c)?;
    let enabled = match skill.index {
        0..=8 => s.mode == 0,
        9 | 18 | 20 | 21 => true,
        10 | 12 => s.mode == 1,
        11 | 14..=17 => s.mode == 2,
        13 => s.mode == 1 || s.mode == 2 && c.constellation >= 4,
        19 | 22 => s.radiance,
        23 => s.mode == 2 && s.order,
        idx => return Err(Failure::unsupported("skill.index", idx)),
    };
    if !enabled {
        return Err(Failure::new(
            "input",
            "character.params.Danica",
            format!(
                "Danica[{}] inactive with this form, radiance, order or constellation",
                skill.index
            ),
        ));
    }
    Ok(s)
}

pub(super) fn ordinary(c: &Character, skill: &Skill, def: &mut SkillDef) -> Result<()> {
    active(c, skill)?;
    if skill.index == 13 {
        def.shield = true;
        def.fixed = E[5][c.skill2];
    }
    Ok(())
}

const STARS: &[(usize, &str)] = &[
    (10, "Guard"),
    (11, "Clean"),
    (19, "BurstFirstStar"),
    (22, "BurstLastStar"),
    (23, "OrderedClean"),
];

pub(super) fn index(token: &str) -> Option<usize> {
    STARS
        .iter()
        .find(|(_, name)| *name == token)
        .map(|&(id, _)| id)
}

pub(super) fn preview(index: usize) -> Option<&'static str> {
    STARS
        .iter()
        .any(|&(i, _)| i == index)
        .then_some(Conduct.branch())
}

pub(super) fn prepare(input: &Input, skill: &Skill, branch: &str) -> Result<Prepared> {
    let c = &input.character;
    let s = active(c, skill)?;
    let name = STARS
        .iter()
        .find(|(id, _)| *id == skill.index)
        .ok_or_else(|| Failure::unsupported("skill.index", skill.index))?
        .1;
    let ratio = match skill.index {
        10 => E[1][c.skill2],
        11 | 23 => E[2][c.skill2],
        19 => Q[1][c.skill3],
        22 => Q[4][c.skill3],
        _ => unreachable!("active stellar hit"),
    };
    let mut strike = Strike::from_atk(input, Conduct, Element::Electro, ratio);
    if matches!(skill.index, 11 | 23) {
        if s.burst {
            strike.skill_bonus =
                super::danica_clean(c.skill3) * if c.constellation >= 1 { 2.2 } else { 1. };
        }
        if skill.index == 23 {
            strike.independent = Independent::Fixed(1.5);
        }
        strike.danica_c6 = c.constellation >= 6;
    }
    strike.prepare(name, branch)
}
