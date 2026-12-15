use super::{Formula, Prepared};
use crate::{
    input::{Character, Skill},
    timeline::Element,
    Failure, Result,
};

use super::tables::{IFA_E, IFA_FIXED, MIZUKI_FIXED, MIZUKI_Q};

pub(super) fn prepare(c: &Character, skill: &Skill) -> Result<Prepared> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    let (name, ratio, fixed) = match (c.name.as_str(), skill.index) {
        ("Ifa", 8) => ("EHeal", IFA_E[c.skill2], IFA_FIXED[c.skill2]),
        ("YumemizukiMizuki", 12) => ("QHeal", MIZUKI_Q[c.skill3], MIZUKI_FIXED[c.skill3]),
        ("YumemizukiMizuki", 13) if c.constellation >= 4 => ("C4ExtraHeal", 2.66, 0.),
        ("YumemizukiMizuki", 13) => {
            return Err(Failure::new(
                "input",
                "character.constellation",
                "C4ExtraHeal requires C4",
            ))
        }
        _ => {
            return Err(Failure::unsupported(
                "skill.index",
                format!("{}[{}]", c.name, skill.index),
            ))
        }
    };
    Ok(Prepared {
        name,
        element: Element::Anemo,
        kind: "heal",
        formula: Formula::Heal {
            stat: crate::panel::Stat::ReactionMastery,
            ratio,
            fixed,
        },
    })
}
