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

fn config(c: &Character) -> Result<Config<'_>> {
    Config::read(
        &c.params,
        &c.name,
        "character.params",
        &["talent2_rate", "enhanced_state", "c1_reaction_active"],
    )
}

pub(super) fn conversion(c: &Character) -> Result<Conversion> {
    let cfg = config(c)?;
    Ok(Conversion::Mizuki {
        enhanced: cfg.flag("enhanced_state")?,
        c1: c.constellation >= 1 && cfg.flag("c1_reaction_active")?,
        c6: c.constellation >= 6,
        e_bonus: 0.00018 + 0.00003 * c.skill2 as f64,
    })
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let cfg = config(c)?;
    if c.talent2() {
        p.add(
            "YumemizukiMizuki.talent2_rate",
            ElementalMastery,
            100. * cfg.number("talent2_rate")?,
        );
    }
    if c.constellation >= 2 && cfg.flag("enhanced_state")? {
        for stat in [
            ResMinusAnemo,
            ResMinusHydro,
            ResMinusCryo,
            ResMinusPyro,
            ResMinusElectro,
        ] {
            p.add("YumemizukiMizuki.C2", stat, 0.2);
        }
    }
    if c.constellation >= 6 {
        p.add("YumemizukiMizuki.C6", SwirlExpectedBonus, 0.3);
        p.add("YumemizukiMizuki.C6", StellarSwirlCritRate, 0.1);
        p.add("YumemizukiMizuki.C6", StellarSwirlCritDamage, 0.2);
    }
    Ok(())
}

pub(super) fn convert(p: &mut Panel, enhanced: bool, c1: bool, c6: bool, e_bonus: f64) {
    let source = p[ElementalMastery];
    if enhanced {
        p.add(
            "YumemizukiMizuki.enhanced_state",
            ElementalMasteryExtra,
            source * 0.1,
        );
        if c6 {
            let excess = (source - 500.).clamp(0., 500.);
            p.add("YumemizukiMizuki.C6", CriticalRate, excess * 0.0004);
            p.add("YumemizukiMizuki.C6", CriticalDamage, excess * 0.0016);
        }
    }
    // E reads total EM. The two conversions above use convertible EM only.
    let total = source + p[ElementalMasteryExtra];
    let stellar = total * e_bonus;
    p.add("YumemizukiMizuki.E", StellarSwirlBonus, stellar);
    p.add("YumemizukiMizuki.E", EnhanceSwirl, 10. * stellar);
    if c1 {
        p.add("YumemizukiMizuki.C1", SwirlExtraDmg, 11. * total);
    }
}

pub(super) fn prepare(input: &Input, skill: &Skill) -> Result<Prepared> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    // The C1 reaction-only flat (5.5 EM) is independent of both direct skills.
    let (name, ratio) = match skill.index {
        14 => ("TalentStellarSwirl", 10.),
        15 if input.character.constellation >= 1 => ("C1StellarSwirl", 4.),
        15 => {
            return Err(Failure::new(
                "input",
                "character.constellation",
                "C1StellarSwirl requires C1",
            ))
        }
        _ => return Err(Failure::unsupported("skill.index", skill.index)),
    };
    let mut strike = Strike::from_atk(input, Reaction::Swirl, Element::Anemo, ratio);
    strike.stat = ReactionMastery;
    strike.prepare(name, "direct_stellarswirl")
}
