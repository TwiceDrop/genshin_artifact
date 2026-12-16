//! Static recommendations score the main stat and all current substats.
//! Only the named targets that provide a published weight vector qualify.
use super::{position, ranked, ROLLS};
use crate::{
    input::{Artifact, Input},
    panel::{
        affix,
        Stat::{self, *},
    },
    Failure, Result,
};
use serde_json::Value;

// Verified with one full-roll probe per attribute and mixed inventories.
// Keep the same summation order for nearly equal candidates.
fn weights(name: &str, params: &Value) -> Result<Vec<(Stat, f64)>> {
    Ok(match name {
        "EscoffierDefault" => vec![
            (ATKPercentage, 1.),
            (Recharge, 0.3),
            (CriticalRate, 1.),
            (CriticalDamage, 1.),
            (CryoBonus, 2.),
        ],
        "GamingDefault" => {
            let reaction = (params["melt_rate"].as_f64().unwrap()
                + params["vaporize_rate"].as_f64().unwrap())
            .min(1.);
            vec![
                (ATKFixed, 0.1),
                (ATKPercentage, 1.),
                (ElementalMastery, reaction),
                (CriticalRate, 1.),
                (CriticalDamage, 1.),
                (PyroBonus, 2.),
            ]
        }
        "SkirkDefault" | "LohenDefault" => vec![
            (ATKPercentage, 1.),
            (CriticalRate, 1.),
            (CriticalDamage, 1.),
            (CryoBonus, 1.),
        ],
        "YumemizukiMizukiDefault" => vec![(ElementalMastery, 1.)],
        "ColumbinaDefault" => vec![
            (ATKFixed, 0.1),
            (ATKPercentage, 0.1),
            (HPFixed, 0.5),
            (HPPercentage, 1.),
            (Recharge, 0.2),
            (ElementalMastery, 0.3),
            (CriticalRate, 1.),
            (CriticalDamage, 1.),
            (HydroBonus, 1.),
        ],
        "ZibaiDefault" | "LinneaDefault" => vec![
            (DEFPercentage, 1.),
            (ElementalMastery, 0.5),
            (CriticalRate, 1.),
            (CriticalDamage, 1.),
            (GeoBonus, 1.),
        ],
        "IllugaDefault" => vec![(Recharge, 1.), (ElementalMastery, 1.)],
        "OroronDefault" => vec![
            (ATKFixed, 0.1),
            (ATKPercentage, 1.),
            (CriticalRate, 1.),
            (CriticalDamage, 1.),
            (ElectroBonus, 1.),
        ],
        "NicoleDefault" => vec![(ATKFixed, 0.1), (ATKPercentage, 1.), (Recharge, 0.8)],
        "SandroneDefault" => vec![
            (ATKPercentage, 1.),
            (ElementalMastery, 0.5),
            (CriticalRate, 1.),
            (CriticalDamage, 1.),
            (CryoBonus, 1.),
        ],
        "AlyoshaDefault" => vec![
            (ATKFixed, 0.1),
            (ATKPercentage, 1.),
            (Recharge, 1.),
            (CriticalRate, 1.),
            (CriticalDamage, 1.),
            (HealingBonus, 0.5),
            (ElectroBonus, 1.),
        ],
        "OdetteDefault" => vec![
            (ATKPercentage, 1.),
            (ElementalMastery, 0.8),
            (CriticalRate, 1.),
            (CriticalDamage, 1.),
        ],
        "YaeMikoSakuraStellar" => vec![
            (ATKFixed, 0.1),
            (ATKPercentage, 1.),
            (ElementalMastery, 1.),
            (CriticalRate, 1.),
            (CriticalDamage, 1.),
            (ElectroBonus, 1.),
        ],
        other => return Err(Failure::unsupported("artifact_rank.goal", other)),
    })
}

pub(crate) fn rank(input: &Input, goal: &Value, items: &[Artifact]) -> Result<Value> {
    input.validate()?;
    let (name, params) = crate::targets::options(input, goal)?;
    let mut weights = weights(name, params)?;
    let total: f64 = weights.iter().map(|(_, w)| w).sum();
    for (key, weight) in &mut weights {
        let unit = match key {
            HealingBonus => 0.045,
            PhysicalBonus => 0.0725,
            HydroBonus | AnemoBonus | CryoBonus | ElectroBonus | PyroBonus | GeoBonus
            | DendroBonus => 0.058,
            _ => ROLLS[position(*key).expect("ranked substat")].high[3],
        };
        *weight /= unit;
    }
    ranked(items, |a| {
        let mut stats = [0.; PhysicalBonus as usize + 1];
        for (key, value) in std::iter::once(&a.main_stat).chain(&a.sub_stats) {
            stats[affix(key)? as usize] += value;
        }
        Ok(weights
            .iter()
            .map(|&(key, w)| w * stats[key as usize])
            .sum::<f64>()
            / total)
    })
}
