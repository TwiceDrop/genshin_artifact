use super::{
    stellar::{Reaction::Conduct, Strike},
    tables::*,
    Formula, Prepared,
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
        &["stellar_conduct_state"],
    )?;
    if c.constellation >= 2 && cfg.flag("stellar_conduct_state")? {
        p.add("Qiqi.C2", ATKPercentage, 0.5);
    }
    Ok(())
}

pub(super) fn heal(c: &Character, skill: &Skill) -> Result<Prepared> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    let (name, ratio, fixed) = match skill.index {
        13 => ("EHeal1", QIQI_ON_HIT[c.skill2], QIQI_ON_HIT_FIXED[c.skill2]),
        14 => (
            "EHeal2",
            QIQI_PERIODIC[c.skill2],
            QIQI_PERIODIC_FIXED[c.skill2],
        ),
        18 => ("QHeal1", QIQI_Q[c.skill3], QIQI_Q_FIXED[c.skill3]),
        idx => return Err(Failure::unsupported("skill.index", idx)),
    };
    Ok(Prepared {
        name,
        element: Element::Cryo,
        kind: "heal",
        formula: Formula::Heal {
            stat: ATK,
            ratio,
            fixed,
        },
    })
}

pub(super) fn prepare(input: &Input, skill: &Skill, branch: &str) -> Result<Prepared> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    if skill.index != 19 {
        return Err(Failure::unsupported("skill.index", skill.index));
    }
    Strike::from_atk(
        input,
        Conduct,
        Element::Cryo,
        QIQI_STELLAR[input.character.skill3],
    )
    .prepare("QStellar", branch)
}
