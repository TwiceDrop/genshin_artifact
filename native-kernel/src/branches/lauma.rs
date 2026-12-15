use super::{Conversion, Formula, Prepared};
use crate::{
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

// Displayed levels 1..=15, including any constellation talent upgrades.
// The burst and shred tables are the user-confirmed values in
// docs/formula-evidence/lauma-confirmation.md and lauma-formula-data.mjs.
use super::tables::HOLD;
const SHRED: [f64; 15] = [
    0.025, 0.05, 0.075, 0.10, 0.125, 0.15, 0.175, 0.20, 0.225, 0.25, 0.28, 0.31, 0.34, 0.37, 0.40,
];
const PRAYER: [f64; 15] = [
    2.222, 2.389, 2.556, 2.778, 2.945, 3.111, 3.334, 3.556, 3.778, 4.000, 4.223, 4.445, 4.723,
    5.000, 5.278,
];
const SEED_PRAYER: [f64; 15] = [
    2.778, 2.986, 3.194, 3.472, 3.680, 3.889, 4.166, 4.444, 4.722, 5.000, 5.277, 5.555, 5.902,
    6.250, 6.597,
];

pub(super) fn conversion(c: &Character) -> Result<Conversion> {
    let cfg = config(c)?;
    let seed_prayer = if cfg.flag("pale_hymn_active")? {
        SEED_PRAYER[c.skill3] + if c.constellation >= 2 { 5. } else { 0. }
    } else {
        0.
    };
    Ok(Conversion::Lauma {
        base: cfg.flag("talent1_active")?,
        skill: c.talent2(),
        seed_prayer,
    })
}

pub(super) fn config(c: &Character) -> Result<Config<'_>> {
    Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "talent1_active",
            "talent2_mode",
            "skill_res_minus_active",
            "pale_hymn_active",
            "grass_count",
        ],
    )
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let cfg = config(c)?;
    p.add("Lauma.base", ElementalMastery, 200.);
    if cfg.flag("skill_res_minus_active")? {
        for stat in [ResMinusDendro, ResMinusHydro] {
            p.add("Lauma.skill_res_minus_active", stat, SHRED[c.skill2]);
        }
    }
    let mode = cfg.number("talent2_mode")?;
    if mode == 2. {
        if c.talent1() {
            p.add("Lauma.full_moon", CriticalMoonbloom, 0.10);
            p.add("Lauma.full_moon", CriticalDamageMoonbloom, 0.20);
        }
        if c.constellation >= 2 {
            p.add("Lauma.C2", EnhanceMoonbloom, 0.40);
        }
        if c.constellation >= 6 {
            p.add("Lauma.C6", ElevateMoonbloom, 0.25);
        }
    } else if mode == 1. && c.talent1() {
        p.add("Lauma.initial_moon", BloomFamilyCritRate, 0.15);
        p.add("Lauma.initial_moon", BloomFamilyCritDamage, 1.);
    } else if mode != 0. && mode != 1. {
        return Err(Failure::unsupported(
            "character.params.Lauma.talent2_mode",
            mode,
        ));
    }
    Ok(())
}

pub(super) fn grass_count(skill: &Skill) -> Result<f64> {
    // The existing skill editor and DSL initialize an omitted count to one.
    let count = if skill.config == "NoConfig" {
        1.
    } else {
        let parameters = Config::read(&skill.config, "Lauma", "skill.config", &["grass_count"])?;
        if parameters.fields.contains_key("grass_count") {
            parameters.number("grass_count")?
        } else {
            1.
        }
    };
    if !(1.0..=3.0).contains(&count) {
        return Err(Failure::unsupported(
            "skill.config.Lauma.grass_count",
            count,
        ));
    }
    Ok(count)
}

pub(super) fn prepare(input: &Input, skill: &Skill) -> Result<Prepared> {
    let c = &input.character;
    let cfg = config(c)?;
    let count = grass_count(skill)?;
    let (name, ratio) = match skill.index {
        9 => ("SkillHold2", HOLD[c.skill2]),
        10 if c.constellation >= 6 => ("C6Sanctuary", 1.85),
        10 => {
            return Err(Failure::new(
                "input",
                "character.constellation",
                "C6Sanctuary requires C6",
            ))
        }
        other => return Err(Failure::unsupported("skill.index", other)),
    };
    // Grass count scales the body. One eligible hit gets one source flat.
    let prayer = if cfg.flag("pale_hymn_active")? {
        PRAYER[c.skill3] + if c.constellation >= 2 { 4. } else { 0. }
    } else {
        0.
    };
    Ok(Prepared {
        name,
        kind: "damage",
        element: Element::Dendro,
        formula: Formula::Moonbloom {
            ratio: ratio * count,
            prayer,
            target_res: input.resistance(Element::Dendro),
        },
    })
}
