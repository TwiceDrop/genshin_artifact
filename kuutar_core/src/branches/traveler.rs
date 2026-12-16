use super::{
    count,
    stellar::{Reaction::*, Strike},
    tables, Prepared,
};
use crate::{
    characters::SkillDef,
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

// Per stack of Cold Glow, read from the ordinary / typed burst bonus fields.
pub(super) const GLOW: [f64; 15] = [
    0.0276, 0.0296, 0.0317, 0.0345, 0.0365, 0.0386, 0.0413, 0.0441, 0.0469, 0.0496, 0.0524, 0.0551,
    0.0586, 0.062, 0.0655,
];
const GLOW_CONDUCT: [f64; 15] = [
    0.0184, 0.0198, 0.0211, 0.023, 0.0244, 0.0257, 0.0276, 0.0294, 0.0312, 0.0331, 0.0349, 0.0368,
    0.0391, 0.0413, 0.0436,
];

fn config(c: &Character) -> Result<Config<'_>> {
    Config::read(
        &c.params,
        &c.name,
        "character.params",
        &["cold_glow_stacks", "radiance_mode", "c2_em_state"],
    )
}

pub(super) fn mode(c: &Character) -> Result<u8> {
    count(&config(c)?, &c.name, "radiance_mode", 2)
}

fn infusion(c: &Character, skill: &Skill) -> Result<bool> {
    // The editor passes true explicitly. Omitted options in saved DSL have
    // always selected physical basic attacks.
    if skill.config == "NoConfig" {
        return Ok(false);
    }
    let cfg = Config::read(&skill.config, &c.name, "skill.config", &["e_infusion"])?;
    Ok(cfg.fields.contains_key("e_infusion") && cfg.flag("e_infusion")?)
}

pub(super) fn convert(p: &mut Panel, mode: u8, mastery: bool) {
    let atk = p[ATK] - p[ATKFromSecondaryConversion];
    if mastery {
        p.add(
            "CryoTraveler.A4",
            ElementalMasteryExtra,
            (atk * 0.08).min(160.),
        );
    }
    let base = match mode {
        1 => StellarConductBaseBonus,
        2 => StellarSwirlBaseBonus,
        _ => return,
    };
    p.add(
        "CryoTraveler.radiance_mode",
        base,
        (atk * 0.000035).min(0.07),
    );
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let cfg = config(c)?;
    if c.constellation >= 2 {
        let state = count(&cfg, &c.name, "c2_em_state", 2)?;
        p.add("CryoTraveler.C2", ElementalMastery, 60. * f64::from(state));
    }
    let n = count(&cfg, &c.name, "cold_glow_stacks", 8)?;
    p.add(
        "CryoTraveler.cold_glow_stacks",
        BonusElementalBurst,
        super::traveler_glow(c.skill3) * f64::from(n),
    );
    Ok(())
}

pub(super) fn ordinary(c: &Character, skill: &Skill, def: &mut SkillDef) -> Result<f64> {
    let infused = infusion(c, skill)?;
    let mode = mode(c)?;
    if skill.index <= 9 {
        if infused {
            def.element = Element::Cryo;
        }
        if mode == 1 && c.talent1() {
            return Ok(0.8);
        }
    }
    if matches!(skill.index, 15 | 16) {
        if mode != 0 {
            return Err(Failure::unsupported(
                "skill.branch",
                format!("{} requires direct stellar damage", def.name),
            ));
        }
        return Ok(1.4);
    }
    Ok(0.)
}

pub(super) fn index(token: &str, branch: &str) -> Option<usize> {
    match (token, branch) {
        ("StellarBurst", "direct_stellarconduct") => Some(13),
        ("StellarSwirlBurst", "direct_stellarswirl") => Some(14),
        ("ChargedIceCondensation1", _) => Some(15),
        ("ChargedIceCondensation2", _) => Some(16),
        _ => None,
    }
}

pub(super) fn prepare(input: &Input, skill: &Skill, branch: &str) -> Result<Prepared> {
    let c = &input.character;
    infusion(c, skill)?;
    let n = f64::from(count(&config(c)?, &c.name, "cold_glow_stacks", 8)?);
    let t = c.skill3;
    let mut strike;
    let name = match skill.index {
        13 => {
            strike = Strike::from_atk(input, Conduct, Element::Cryo, tables::JAVELIN_CONDUCT[t]);
            strike.skill_bonus = GLOW_CONDUCT[t] * n;
            "StellarBurst"
        }
        14 => {
            strike = Strike::from_atk(input, Swirl, Element::Cryo, tables::JAVELIN_SWIRL[t]);
            strike.skill_bonus = super::traveler_glow(t) * n;
            "StellarSwirlBurst"
        }
        15 | 16 => {
            let reaction = match mode(c)? {
                1 => Conduct,
                2 => Swirl,
                _ => return Err(Failure::unsupported("skill.branch", branch)),
            };
            let row = tables::ordinary(&c.name)
                .iter()
                .find(|row| row.0 == skill.index)
                .ok_or_else(|| Failure::unsupported("skill.index", skill.index))?;
            strike = Strike::from_atk(input, reaction, Element::Cryo, row.5[c.skill1]);
            strike.base_atk_ratio = 1.4;
            row.1
        }
        _ => return Err(Failure::unsupported("skill.index", skill.index)),
    };
    strike.prepare(name, branch)
}
