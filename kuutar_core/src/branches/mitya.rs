use super::{
    count, mitya_stellar_ratio,
    stellar::{Reaction::Conduct, Strike},
    tables::MITYA_BURST_EM,
    Prepared,
};
use crate::{
    characters::SkillDef,
    input::{Character, Config, Input, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

// Single-hit controls describe resources at the hit. Clocked beacon creation
// and consumption remain in special::Mitya, shared with the team timeline.
struct Core {
    mode: u8,
    beacons: u8,
    front: bool,
    crit: u8,
    field: Option<u8>,
}

fn core(c: &Character) -> Result<Core> {
    let cfg = Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "core_mode",
            "beacons",
            "crit_stacks",
            "on_field",
            "polestar",
            "field_hits",
        ],
    )?;
    Ok(Core {
        mode: count(&cfg, &c.name, "core_mode", 2)?,
        beacons: count(&cfg, &c.name, "beacons", 5)?.min(if c.constellation >= 1 { 5 } else { 4 }),
        front: cfg.flag("on_field")?,
        crit: count(&cfg, &c.name, "crit_stacks", 4)?,
        field: if cfg.flag("polestar")? {
            Some(count(&cfg, &c.name, "field_hits", 12)?)
        } else {
            None
        },
    })
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let core = core(c)?;
    p.add("Mitya.base", ElementalMastery, 100.);
    if c.talent1() && core.mode == 1 {
        p.add("Mitya.A1", ElementalMastery, 30. * f64::from(core.beacons));
    }
    if c.talent2() {
        p.add("Mitya.A4", CriticalRate, 0.05 * f64::from(core.crit));
    }
    if c.constellation >= 1 && core.mode != 0 && core.front {
        p.add("Mitya.C1", CriticalDamage, 0.4);
    }
    if c.constellation >= 2 && core.mode != 0 {
        if core.mode == 1 {
            p.add("Mitya.C2", ElementalMastery, 123.);
        } else if core.front {
            p.add("Mitya.C2", ElementalMastery, 234.);
        }
    }
    if c.constellation >= 6 {
        p.add("Mitya.C6", StellarConductElevation, 0.2);
    }
    Ok(())
}

// A selected shared field owns its hit count, including zero. C2 is a
// personal effect, gated by the core and the presence of either field.
pub(crate) fn polestar<'a>(
    c: &Character,
    p: &mut Panel,
    shared: Option<(&'a str, u8)>,
) -> Result<Option<(&'a str, u8)>> {
    let state = core(c)?;
    let field = shared.or_else(|| state.field.map(|n| ("Mitya.polestar", n)));
    if c.constellation >= 2 && state.mode != 0 && field.is_some() {
        p.add("Mitya.C2", ResMinusElectro, 0.2);
        p.add("Mitya.C2", ResMinusCryo, 0.2);
    }
    Ok(field)
}

pub(super) fn ordinary(c: &Character, skill: &Skill, def: &mut SkillDef) -> Result<()> {
    let state = core(c)?;
    match skill.index {
        7 if state.mode != 2 || state.beacons == 0 => return Err(inactive(skill.index)),
        11 if state.mode != 1 => return Err(inactive(skill.index)),
        11 if c.constellation >= 6 => def.atk *= 1.15,
        14 => def.em = MITYA_BURST_EM[c.skill3],
        _ => (),
    }
    Ok(())
}

fn inactive(idx: usize) -> Failure {
    Failure::new(
        "input",
        "character.params.Mitya",
        format!("Mitya[{idx}] inactive with this core, beacon count or constellation"),
    )
}

pub(super) fn prepare(input: &Input, skill: &Skill, branch: &str) -> Result<Prepared> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    let c = &input.character;
    let state = core(c)?;
    let (name, ratio) = match skill.index {
        8 if state.mode == 2 && state.beacons > 0 => {
            ("GradientStellar", mitya_stellar_ratio("gradient", c))
        }
        12 if state.mode == 1 => ("OverflowStellar", mitya_stellar_ratio("overflow", c)),
        13 if state.mode == 1 && state.beacons > 0 => (
            "DetonationStellar",
            mitya_stellar_ratio("detonation", c) * f64::from(state.beacons),
        ),
        15 if state.mode != 0 && c.constellation >= 4 => {
            ("C4Stellar", mitya_stellar_ratio("c4", c))
        }
        8 | 12 | 13 | 15 => return Err(inactive(skill.index)),
        idx => return Err(Failure::unsupported("skill.index", idx)),
    };
    let bonus = if state.mode == 1 && c.constellation >= 6 {
        1.15
    } else {
        1.
    };
    let mut strike = Strike::from_atk(input, Conduct, Element::Electro, ratio);
    strike.stat = ReactionMastery;
    strike.independent = super::stellar::Independent::Fixed(bonus);
    strike.prepare(name, branch)
}
