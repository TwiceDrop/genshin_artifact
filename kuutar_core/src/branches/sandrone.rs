use super::{
    stellar::{Reaction, Strike},
    Conversion, Prepared,
};
use crate::{
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

use super::tables::{BEAM, PRISM, RAY};

fn config(c: &Character) -> Result<Config<'_>> {
    Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "stellar_base_active",
            "em_conversion_active",
            "c1_team_stellar",
            "c6_elevate_active",
        ],
    )
}

pub(super) fn conversion(c: &Character) -> Result<Conversion> {
    let cfg = config(c)?;
    Ok(Conversion::Sandrone {
        base: cfg.flag("stellar_base_active")?,
        mastery: c.talent2() && cfg.flag("em_conversion_active")?,
    })
}

pub(super) fn convert(p: &mut Panel, base: bool, mastery: bool) {
    let atk = p[ATK] - p[ATKFromSecondaryConversion];
    if mastery {
        p.add(
            "Sandrone.em_conversion_active",
            ElementalMasteryExtra,
            (atk * 0.08).min(160.),
        );
    }
    if base {
        for stat in [StellarSwirlBaseBonus, StellarConductBaseBonus] {
            p.add(
                "Sandrone.stellar_base_active",
                stat,
                (atk * 0.00007).min(0.14),
            );
        }
    }
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let cfg = config(c)?;
    if c.constellation >= 1 && cfg.flag("c1_team_stellar")? {
        for stat in [StellarSwirlBonus, EnhanceStellarSuperconduct] {
            p.add("Sandrone.C1", stat, 0.3);
        }
    }
    if c.constellation >= 6 && cfg.flag("c6_elevate_active")? {
        for stat in [StellarSwirlElevation, StellarConductElevation] {
            p.add("Sandrone.C6", stat, 0.2);
        }
    }
    Ok(())
}

const SKILLS: [(&str, usize, usize); 5] = [
    ("ChargedRayStellar", 5, 18),
    ("SkillPrismStellar", 11, 19),
    ("BurstBeamStellar", 14, 20),
    ("C4Resonator", 15, 21),
    ("C6ClusterStellar", 17, 22),
];

pub(super) fn index(token: &str, branch: &str) -> Option<usize> {
    let &(_, conduct, swirl) = SKILLS.iter().find(|row| row.0 == token)?;
    match branch {
        "direct_stellarconduct" => Some(conduct),
        "direct_stellarswirl" => Some(swirl),
        _ => None,
    }
}

pub(super) fn preview(index: usize) -> Option<&'static str> {
    SKILLS.iter().find_map(|&(_, conduct, swirl)| {
        if conduct == index {
            Some(Reaction::Conduct.branch())
        } else if swirl == index {
            Some(Reaction::Swirl.branch())
        } else {
            None
        }
    })
}

// These are the pre-existing editor defaults for omitted DSL options.
// The obsolete stellarconduct_hits is accepted by existing presets, but the
// field coefficient comes solely from the panel's active resonance.
#[derive(Default)]
struct Options {
    ray: f64,
    overcharge: bool,
    tactics: f64,
}

fn options(skill: &Skill) -> Result<Options> {
    let mut values = Options::default();
    if skill.config != "NoConfig" {
        let cfg = Config::read(
            &skill.config,
            "Sandrone",
            "skill.config",
            &[
                "c2_ray_stacks",
                "prism_overcharge",
                "burst_tactics_stacks",
                "stellarconduct_hits",
            ],
        )?;
        if cfg.fields.contains_key("c2_ray_stacks") {
            values.ray = cfg.number("c2_ray_stacks")?.clamp(0., 3.);
        }
        if cfg.fields.contains_key("prism_overcharge") {
            values.overcharge = cfg.flag("prism_overcharge")?;
        }
        if cfg.fields.contains_key("burst_tactics_stacks") {
            values.tactics = cfg.number("burst_tactics_stacks")?.clamp(0., 10.);
        }
    }
    Ok(values)
}

pub(super) fn ordinary(c: &Character, skill: &Skill, atk: &mut f64) -> Result<f64> {
    let s = options(skill)?;
    match skill.index {
        4 if c.constellation >= 2 => return Ok(0.4 + 0.2 * s.ray),
        13 if c.talent1() => *atk *= 1. + 0.1 * s.tactics,
        16 if c.constellation < 6 => {
            return Err(Failure::new(
                "input",
                "character.constellation",
                "C6Cluster requires C6",
            ))
        }
        _ => (),
    }
    Ok(0.)
}

pub(super) fn prepare(input: &Input, skill: &Skill, branch: &str) -> Result<Prepared> {
    let c = &input.character;
    let &(name, conduct, _) = SKILLS
        .iter()
        .find(|row| index(row.0, branch) == Some(skill.index))
        .ok_or_else(|| {
            Failure::unsupported(
                "skill.branch",
                format!("Sandrone[{}].{branch}", skill.index),
            )
        })?;
    let s = options(skill)?;
    let mut extra_cd = 0.;
    let mut bonus = 1.;
    let ratios = match conduct {
        5 => {
            if c.constellation >= 2 {
                extra_cd = 0.4 + 0.2 * s.ray;
            }
            RAY[c.skill1]
        }
        11 => {
            if c.talent1() && s.overcharge {
                bonus = 4.;
            }
            PRISM[c.skill2]
        }
        14 => {
            if c.talent1() {
                bonus += 0.1 * s.tactics;
            }
            BEAM[c.skill3]
        }
        15 if c.constellation >= 4 => (1.25, 1.875),
        17 if c.constellation >= 6 => (0.8, 1.2),
        _ => {
            return Err(Failure::new(
                "input",
                "character.constellation",
                format!("{name} locked"),
            ))
        }
    };
    let (reaction, ratio) = if skill.index == conduct {
        (Reaction::Conduct, ratios.0)
    } else {
        (Reaction::Swirl, ratios.1)
    };
    let mut strike = Strike::from_atk(input, reaction, Element::Cryo, ratio * bonus);
    strike.extra_cd = extra_cd;
    strike.prepare(name, branch)
}
