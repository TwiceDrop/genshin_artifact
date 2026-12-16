use super::{
    count, ordinary,
    stellar::{Reaction::Swirl, Strike},
    Prepared,
};
use crate::{
    characters::SkillDef,
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

struct State {
    stance: bool,
    radiance: bool,
    stacks: u8,
    allies: u8,
    others: u8,
}

fn state(c: &Character) -> Result<State> {
    let cfg = Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "stance",
            "radiance",
            "disciplinary_stacks",
            "anemo_cryo_count",
            "other_count",
        ],
    )?;
    let stance = cfg.flag("stance")?;
    let stacks = count(&cfg, &c.name, "disciplinary_stacks", 6)?;
    let allies = count(&cfg, &c.name, "anemo_cryo_count", 4)?;
    if allies == 0 {
        return Err(Failure::unsupported(
            "character.params.Vesna.anemo_cryo_count",
            0,
        ));
    }
    Ok(State {
        stance,
        radiance: cfg.flag("radiance")?,
        stacks: if !c.talent1() {
            0
        } else if c.constellation >= 2 && stance {
            6
        } else {
            stacks
        },
        allies,
        others: count(&cfg, &c.name, "other_count", 3)?,
    })
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let s = state(c)?;
    p.add("Vesna.A1", VesnaDiscipline, f64::from(s.stacks));
    if c.talent2() && s.radiance {
        let mult = if c.constellation >= 4 { 3. } else { 1. };
        p.add("Vesna.A4", ATKPercentage, 0.06 * f64::from(s.allies) * mult);
        p.add(
            "Vesna.A4",
            ElementalMastery,
            25. * f64::from(s.others) * mult,
        );
    }
    if c.constellation >= 1 && s.stance {
        p.add("Vesna.C1", StellarSwirlBonus, 0.2);
    }
    if c.constellation >= 2 && s.stacks == 6 {
        p.add("Vesna.C2", ATKPercentage, 0.4);
    }
    if c.constellation >= 6 {
        p.add("Vesna.C6", StellarSwirlElevation, 0.2);
    }
    Ok(())
}

fn spirit(idx: usize) -> bool {
    matches!(idx, 13..=15 | 17 | 19)
}

pub(super) fn preview(c: &Character, index: usize) -> Result<Option<&'static str>> {
    Ok((spirit(index) && state(c)?.radiance).then_some(Swirl.branch()))
}

pub(super) fn index(token: &str) -> Option<usize> {
    ordinary::index("Vesna", token, "normal").filter(|&idx| spirit(idx))
}

fn skill_state(c: &Character, skill: &Skill, stellar: bool) -> Result<State> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    if matches!(skill.index, 18 | 19) && c.constellation < 6 {
        return Err(Failure::new(
            "input",
            "character.constellation",
            "C6Body and C6Spirit require C6",
        ));
    }
    let s = state(c)?;
    if stellar != (s.radiance && spirit(skill.index)) {
        return Err(Failure::new(
            "input",
            "character.params.Vesna.radiance",
            format!("Vesna[{}] inactive with this radiance setting", skill.index),
        ));
    }
    Ok(s)
}

fn discipline(s: &State) -> f64 {
    1. + 0.1 * f64::from(s.stacks)
}

pub(super) fn ordinary(c: &Character, skill: &Skill, def: &mut SkillDef) -> Result<()> {
    let s = skill_state(c, skill, false)?;
    if skill.index <= 9 && s.stance {
        def.element = Element::Anemo;
    }
    if spirit(skill.index) {
        def.atk *= discipline(&s);
    }
    Ok(())
}

pub(super) fn prepare(input: &Input, skill: &Skill, branch: &str) -> Result<Prepared> {
    let c = &input.character;
    let s = skill_state(c, skill, true)?;
    let def = ordinary::definition(c, skill.index)?;
    Strike::from_atk(input, Swirl, def.element, def.atk * discipline(&s)).prepare(def.name, branch)
}
