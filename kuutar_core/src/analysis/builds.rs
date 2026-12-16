//! A result list shares the skill bindings, but each row has its own
//! loadout, including set effects and conversions from the perturbed stat.
use super::{bindings, Bindings};
use crate::{
    equipment::Loadout,
    input::{Artifact, Input, Skill},
    panel::{pieces, Stat::*},
    search::SearchControl,
    special::Damage,
    timeline::Element,
    Failure, Result,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BuildPreviews {
    input: Input,
    skill: Skill,
    infusion: Option<Element>,
    builds: Vec<Vec<Artifact>>,
}

fn changed(before: Damage, after: Damage) -> bool {
    [
        (before.expectation, after.expectation),
        (before.critical, after.critical),
        (before.non_critical, after.non_critical),
    ]
    .into_iter()
    .any(|(a, b)| (b - a).abs() > 1e-7 * a.abs().max(1.))
}

impl BuildPreviews {
    pub(crate) fn run(&self, control: &SearchControl<'_>) -> Result<Value> {
        let calculator = Loadout::prepare(&self.input, false)?;
        let hits = bindings(&self.input, &self.skill, self.infusion)?;
        let mut rows = Vec::with_capacity(self.builds.len());
        for (index, build) in self.builds.iter().enumerate() {
            if control.cancelled.load(Ordering::Acquire) {
                return Err(Failure::new(
                    "cancelled",
                    format!("builds[{index}]"),
                    "cancelled",
                ));
            }
            rows.push(match self.row(&calculator, &hits, build) {
                Ok(row) => row,
                Err(error) => json!({"error":error.at(format!("builds[{index}]"))}),
            });
        }
        Ok(Value::Array(rows))
    }

    fn row(&self, calc: &Loadout, hits: &Bindings, items: &[Artifact]) -> Result<Value> {
        let gear = pieces(items)?;
        let pieces = gear.iter().collect::<Vec<_>>();
        let panel = calc.equip(&pieces, None)?;
        let (before, results): (Vec<Damage>, Vec<Value>) = hits
            .iter()
            .map(|(key, hit)| hit.describe_with_damage(&panel, key, &self.input.character.name))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .unzip();
        let crit = before.iter().any(|d| d.critical != d.non_critical);
        let mut attributes = Vec::new();
        for (key, stat, amount, total, percent) in [
            ("hp", HPFixed, 100., HP, false),
            ("atk", ATKFixed, 10., ATK, false),
            ("def", DEFFixed, 10., DEF, false),
            (
                "elemental_mastery",
                ElementalMastery,
                20.,
                ReactionMastery,
                false,
            ),
            ("recharge", Recharge, 0.1, Recharge, true),
            ("critical", CriticalRate, -0.1, CriticalRate, true),
            ("critical_damage", CriticalDamage, 0.1, CriticalDamage, true),
        ] {
            let modified = calc.equip(&pieces, Some((stat, amount)))?;
            let mut relevant = crit && matches!(stat, CriticalRate | CriticalDamage);
            for ((_, hit), damage) in hits.iter().zip(&before) {
                relevant |= changed(*damage, hit.calculate(&modified)?);
            }
            if relevant {
                attributes.push(json!({"key":key,"value":panel[total],"percent":percent}));
            }
        }
        Ok(json!({"results":results,"recharge":panel[Recharge],"attributes":attributes}))
    }
}
