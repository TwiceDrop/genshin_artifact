use super::{
    count,
    stellar::{
        Reaction::{self, *},
        Strike,
    },
    tables::*,
    Prepared,
};
use crate::{
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

fn config(c: &Character) -> Result<Config<'_>> {
    Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "radiance_mode",
            "marvelous_splendor_stacks",
            "snow_swan_dream",
            "solo_dance_double",
        ],
    )
}

pub(super) fn mode(c: &Character) -> Result<u8> {
    count(&config(c)?, &c.name, "radiance_mode", 2)
}

pub(super) fn convert(p: &mut Panel, mode: u8) {
    let key = match mode {
        1 => StellarConductBaseBonus,
        2 => StellarSwirlBaseBonus,
        _ => return,
    };
    let atk = p[ATK] - p[ATKFromSecondaryConversion];
    p.add("Odette.radiance_mode", key, (atk * 0.00007).min(0.14));
}

pub(super) fn independent(p: &Panel, team: bool) -> f64 {
    let atk = if team {
        p[ATK]
    } else {
        p[ATK] - p[ATKFromSecondaryConversion]
    };
    independent_at(atk)
}

pub(super) fn independent_at(atk:f64) -> f64 {
    1. + ((atk - 1000.) * 0.00015).clamp(0., 0.30)
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let cfg = config(c)?;
    let stacks = count(&cfg, &c.name, "marvelous_splendor_stacks", 6)?;
    let stacks = if c.talent1() {
        stacks.min(if c.constellation >= 1 { 6 } else { 4 })
    } else {
        0
    };
    for key in [EnhanceStellarSuperconduct, StellarSwirlBonus] {
        p.add(
            "Odette.marvelous_splendor_stacks",
            key,
            0.15 * f64::from(stacks),
        );
        if cfg.flag("snow_swan_dream")? {
            p.add("Odette.snow_swan_dream", key, 0.14 + 0.04 * c.skill3 as f64);
        }
    }
    if c.constellation >= 2 {
        p.add("Odette.C2", ATKPercentage, 0.07 * f64::from(stacks));
        let mode = mode(c)?;
        if mode != 0 && cfg.flag("solo_dance_double")? {
            p.add("Odette.C2", ResMinusCryo, 0.2);
            p.add(
                "Odette.C2",
                if mode == 1 {
                    ResMinusElectro
                } else {
                    ResMinusAnemo
                },
                0.2,
            );
        }
    }
    if c.constellation >= 6 && stacks > 0 {
        p.add("Odette.C6", StellarConductElevation, 0.45);
        p.add("Odette.C6", StellarSwirlElevation, 0.45);
    }
    Ok(())
}

const SKILLS: [(&str, usize, Reaction, u8); 10] = [
    ("CodaStellarConduct", 12, Conduct, 0),
    ("CodaStellarSwirl", 13, Swirl, 0),
    ("PlumeStellarConduct", 15, Conduct, 0),
    ("PlumeStellarSwirl", 16, Swirl, 0),
    ("WingStellarConduct", 18, Conduct, 0),
    ("WingStellarSwirl", 19, Swirl, 0),
    ("C1StellarConduct", 22, Conduct, 1),
    ("C1StellarSwirl", 23, Swirl, 1),
    ("C4StellarConduct", 24, Conduct, 4),
    ("C4StellarSwirl", 25, Swirl, 4),
];

pub(super) fn index(token: &str, branch: &str) -> Option<usize> {
    SKILLS
        .iter()
        .find(|row| row.0 == token && row.2.branch() == branch)
        .map(|row| row.1)
}

pub(super) fn preview(index: usize) -> Option<&'static str> {
    SKILLS.iter().find(|r| r.1 == index).map(|r| r.2.branch())
}

pub(super) fn prepare(input: &Input, skill: &Skill, branch: &str) -> Result<Prepared> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    let c = &input.character;
    let &(name, id, reaction, minimum) = SKILLS
        .iter()
        .find(|row| row.1 == skill.index)
        .ok_or_else(|| Failure::unsupported("skill.index", skill.index))?;
    if c.constellation < minimum {
        return Err(Failure::new(
            "input",
            "character.constellation",
            format!("{name} requires C{minimum}"),
        ));
    }
    let t = c.skill2;
    let ratio = match id {
        12 => CODA_CONDUCT[t],
        13 => CODA_SWIRL[t],
        15 => PLUME_CONDUCT[t],
        16 => PLUME_SWIRL[t],
        18 => WING_CONDUCT[t],
        19 => WING_SWIRL[t],
        22 => 3.,
        23 => 4.5,
        24 => 0.66,
        25 => 0.99,
        _ => unreachable!("only declared Odette skills"),
    };
    let mut strike = Strike::from_atk(input, reaction, Element::Cryo, ratio);
    if c.talent2() {
        strike.independent = super::stellar::Independent::OdetteA4;
    }
    strike.prepare(name, branch)
}
