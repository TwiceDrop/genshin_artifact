use super::{
    count,
    stellar::{
        Independent,
        Reaction::{Conduct, Swirl},
        Strike,
    },
    tables::{ANASTASYA_S2 as E, ANASTASYA_S3 as Q},
    Prepared,
};
use crate::{
    characters::SkillDef,
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

struct Protection {
    mode: u8,
    radiance: u8,
    cryo_honors: f64,
    non_cryo_honors: f64,
    burst: bool,
}

fn protection(c: &Character) -> Result<Protection> {
    let cfg = Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "protection",
            "radiance",
            "honors",
            "cryo_honors",
            "non_cryo_honors",
            "burst_active",
        ],
    )?;
    let (cryo_honors, non_cryo_honors) = if cfg.fields.contains_key("honors") {
        // A legacy DSL state can override an already split base configuration.
        (cfg.number("honors")?, 0.)
    } else {
        (cfg.number("cryo_honors")?, cfg.number("non_cryo_honors")?)
    };
    let honors = cryo_honors + non_cryo_honors;
    if cryo_honors < 0. || non_cryo_honors < 0. || honors > 4. {
        return Err(Failure::unsupported(
            "character.params.Anastasya.honors",
            format!("cryo_honors={cryo_honors}, non_cryo_honors={non_cryo_honors}"),
        ));
    }
    Ok(Protection {
        mode: count(&cfg, &c.name, "protection", 2)?,
        radiance: count(&cfg, &c.name, "radiance", 2)?,
        cryo_honors,
        non_cryo_honors,
        burst: cfg.flag("burst_active")?,
    })
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let state = protection(c)?;
    if c.talent1() {
        let scale = if c.constellation >= 4 { 1.3 } else { 1. };
        p.add(
            "Anastasya.A1",
            CriticalDamage,
            (state.cryo_honors + state.non_cryo_honors) * scale * 0.12,
        );
        if c.constellation >= 1 {
            p.add(
                "Anastasya.C1",
                ATKPercentage,
                state.cryo_honors * scale * 0.15,
            );
            p.add(
                "Anastasya.C1",
                ElementalMastery,
                state.non_cryo_honors * scale * 60.,
            );
        }
    }
    if state.mode != 2 && state.burst {
        for key in [EnhanceStellarSuperconduct, StellarSwirlBonus] {
            p.add(
                "Anastasya.MercyBurst",
                key,
                super::anastasya_mercy(c.skill3),
            );
        }
    }
    if c.constellation >= 2 {
        if state.mode == 1 {
            for key in [StellarConductCritDamage, StellarSwirlCritDamage] {
                p.add("Anastasya.C2", key, 0.5);
            }
        }
        for key in [StellarConductElevation, StellarSwirlElevation] {
            p.add("Anastasya.C2", key, 0.05);
            if c.constellation >= 6 && state.mode != 0 {
                p.add("Anastasya.C6", key, if state.mode == 2 { 0.2 } else { 0.1 });
            }
        }
    }
    Ok(())
}

// Crown and Lance final hits share the ordinary token. Other stellar hits
// always use the conduct column unless Swirl radiance is selected.
const STARS: &[(usize, &str)] = &[
    (13, "CrownFinal"),
    (19, "LanceFinal1"),
    (20, "LanceFinal2"),
    (21, "LanceFinal3"),
    (22, "LanceFinal4"),
    (23, "LanceFinal5"),
    (25, "CrownExtra"),
    (26, "Return"),
    (27, "GloryBurst"),
    (29, "Judgment1"),
    (30, "Judgment2"),
    (31, "Judgment3"),
    (32, "EncoreReturn"),
    (33, "EncoreJudgment"),
];

pub(super) fn index(token: &str) -> Option<usize> {
    STARS
        .iter()
        .find(|(_, name)| *name == token)
        .map(|&(id, _)| id)
}

fn stellar(index: usize, radiance: u8) -> bool {
    match index {
        13 | 19..=23 => radiance != 0,
        25..=27 | 29..=33 => true,
        _ => false,
    }
}

pub(super) fn preview(c: &Character, index: usize) -> Result<Option<&'static str>> {
    let radiance = protection(c)?.radiance;
    Ok(stellar(index, radiance).then(|| {
        if radiance == 2 {
            Swirl.branch()
        } else {
            Conduct.branch()
        }
    }))
}

fn active(c: &Character, skill: &Skill, direct: bool) -> Result<Protection> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    let s = protection(c)?;
    let enabled = match skill.index {
        0..=6 | 24 | 26 => s.mode != 2,
        7..=11 => true,
        12 | 13 => s.mode == 1,
        14..=23 | 27..=31 => s.mode == 2,
        25 => s.mode != 2 && s.burst,
        32 => c.constellation >= 6 && s.mode == 1,
        33 => c.constellation >= 6 && s.mode == 2,
        idx => return Err(Failure::unsupported("skill.index", idx)),
    };
    if !enabled || direct != stellar(skill.index, s.radiance) {
        return Err(Failure::new(
            "input",
            "character.params.Anastasya",
            format!(
                "Anastasya[{}] inactive with this protection, radiance, burst or constellation",
                skill.index
            ),
        ));
    }
    Ok(s)
}

pub(super) fn ordinary(c: &Character, skill: &Skill, def: &mut SkillDef) -> Result<()> {
    active(c, skill, false)?;
    if c.constellation >= 2 && matches!(skill.index, 14..=23 | 28) {
        def.atk *= 1.3;
    }
    Ok(())
}

pub(super) fn prepare(input: &Input, skill: &Skill, branch: &str) -> Result<Prepared> {
    let c = &input.character;
    let s = active(c, skill, true)?;
    let name = STARS
        .iter()
        .find(|(id, _)| *id == skill.index)
        .expect("active stellar hit")
        .1;
    let swirl = s.radiance == 2;
    let column = usize::from(swirl);
    let ratio = match skill.index {
        13 => E[3 + column][c.skill2],
        idx @ 19..=23 => E[10 + (idx - 19) * 2 + column][c.skill2],
        25 => Q[2 + column][c.skill3],
        26 | 32 => Q[4 + column][c.skill3],
        27 => Q[6 + column][c.skill3],
        idx @ 29..=31 => Q[9 + (idx - 29) * 2 + column][c.skill3],
        33 => Q[13 + column][c.skill3],
        _ => unreachable!("active stellar hit"),
    };
    let mut strike = Strike::from_atk(
        input,
        if swirl { Swirl } else { Conduct },
        Element::Cryo,
        ratio,
    );
    let c2 = if c.constellation >= 2 && s.mode == 2 {
        1.3
    } else {
        1.
    };
    let encore = match skill.index {
        32 => 2.,
        33 => 2.5,
        _ => 1.,
    };
    strike.independent = Independent::Fixed(c2 * encore);
    if c.talent2() {
        strike.swirl_coefficient = 1.1;
    }
    strike.prepare(name, branch)
}
