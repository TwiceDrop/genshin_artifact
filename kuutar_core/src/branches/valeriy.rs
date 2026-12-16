use super::{
    count,
    tables::{VALERIY_DIRECTIVE, VALERIY_FIXED},
};
use crate::{
    characters::SkillDef,
    hit::Adjustment,
    input::{Character, Config, Skill},
    panel::{Panel, Stat::*},
    Result,
};

fn config(c: &Character) -> Result<Config<'_>> {
    Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "radiance",
            "directive",
            "momentum",
            "shield_overflow",
            "c2_active",
            "c6_active",
            "on_field",
        ],
    )
}

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let cfg = config(c)?;
    if c.constellation >= 2 && cfg.flag("c2_active")? {
        p.add("Valeriy.C2", ElementalMastery, 100.);
    }
    if c.constellation >= 6 && cfg.flag("c6_active")? {
        p.add("Valeriy.C6", CriticalElectro, 0.1);
        p.add("Valeriy.C6", StellarConductCritDamageElectro, 0.4);
    }
    Ok(())
}

pub(super) fn ordinary(
    c: &Character,
    skill: &Skill,
    def: &mut SkillDef,
    adj: &mut Adjustment,
) -> Result<f64> {
    let cfg = config(c)?;
    if skill.index == 9 {
        def.shield = true;
        def.fixed = VALERIY_FIXED[c.skill2];
        if c.constellation >= 2 {
            def.atk += 0.08 * f64::from(count(&cfg, &c.name, "shield_overflow", 20)?);
        }
        return Ok(0.);
    }
    if c.constellation >= 6 && matches!(skill.index, 4 | 11) {
        adj.bonus += 1.;
    }
    if matches!(skill.index, 4 | 8 | 10 | 11)
        && cfg.flag("directive")?
        && cfg.flag("on_field")?
        && !cfg.flag("radiance")?
    {
        let cap = if c.constellation >= 4 { 130 } else { 100 };
        let momentum = count(&cfg, &c.name, "momentum", 130)?.min(cap);
        let a4 = if c.talent2() {
            0.003 * f64::from(momentum)
        } else {
            0.
        };
        return Ok(VALERIY_DIRECTIVE[c.skill1] + a4);
    }
    Ok(0.)
}
