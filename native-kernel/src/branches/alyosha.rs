use super::{count, Formula, Prepared};
use crate::{
    input::{Character, Config, Skill},
    panel::{Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};

// Hunter's Precision, elemental skill levels 1–15.
const PRECISION: [f64; 15] = [
    0.1166, 0.1272, 0.1378, 0.1484, 0.159, 0.1696, 0.1802, 0.1908, 0.2014, 0.212, 0.2247, 0.2374,
    0.2502, 0.2629, 0.2756,
];

pub(super) fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let cfg = Config::read(
        &c.params,
        &c.name,
        "character.params",
        &["hunter_precision_stacks", "stellar_conduct_state"],
    )?;
    let cap = if c.constellation >= 6 { 2 } else { 1 };
    let n = count(&cfg, &c.name, "hunter_precision_stacks", 2)?.min(cap);
    p.add(
        "Alyosha.precision",
        ATKPercentage,
        f64::from(n) * PRECISION[c.skill2],
    );
    if n == 2 {
        p.add("Alyosha.C6", ElementalMastery, 100.);
    }
    if cfg.flag("stellar_conduct_state")? {
        p.add("Alyosha.stellar", EnhanceStellarSuperconduct, 0.2);
    }
    Ok(())
}

pub(super) fn heal(c: &Character, skill: &Skill) -> Result<Prepared> {
    if skill.config != "NoConfig" {
        return Err(Failure::unsupported("skill.config", &skill.config));
    }
    let (name, ratio) = match skill.index {
        13 => ("QTugarinHeal", 1.2),
        14 if c.constellation >= 4 => ("C4TugarinHeal", 0.6),
        14 => {
            return Err(Failure::new(
                "input",
                "character.constellation",
                "C4TugarinHeal requires C4",
            ))
        }
        idx => return Err(Failure::unsupported("skill.index", idx)),
    };
    Ok(Prepared {
        name,
        element: Element::Electro,
        kind: "heal",
        formula: Formula::Heal {
            stat: ATK,
            ratio,
            fixed: 0.,
        },
    })
}
