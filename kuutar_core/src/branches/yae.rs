use super::{
    count,
    stellar::{Reaction::Conduct, Strike},
    Prepared,
};
use crate::{
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let cfg = Config::read(
        &c.params,
        &c.name,
        "character.params",
        &["stellar_conduct_state", "sakura_level"],
    )?;
    if cfg.flag("stellar_conduct_state")? {
        if c.constellation >= 2 {
            let level = count(&cfg, &c.name, "sakura_level", 4)?;
            p.add(
                "YaeMiko.C2",
                ElementalMastery,
                [0., 60., 90., 120., 200.][level as usize],
            );
        }
        if c.constellation >= 6 {
            p.add("YaeMiko.C6", StellarConductCritDamage, 2.);
        }
    }
    Ok(())
}

pub(super) fn burst_active(skill: &Skill) -> Result<bool> {
    if skill.config == "NoConfig" {
        return Ok(false);
    }
    let cfg = Config::read(&skill.config, "YaeMiko", "skill.config", &["c4_q_buff"])?;
    Ok(cfg.fields.contains_key("c4_q_buff") && cfg.flag("c4_q_buff")?)
}

pub(super) fn prepare(input: &Input, skill: &Skill, branch: &str) -> Result<Prepared> {
    burst_active(skill)?;
    let c = &input.character;
    let (name, ratio) = match skill.index {
        14 if c.talent1() => ("A1LightningStellar", 0.5),
        16 if c.talent2() => ("A4LightningStellar", 2.),
        14 | 16 => {
            return Err(Failure::new(
                "input",
                "character.level",
                "lightning talent locked",
            ))
        }
        other => return Err(Failure::unsupported("skill.index", other)),
    };
    Strike::from_atk(input, Conduct, Element::Electro, ratio).prepare(name, branch)
}
