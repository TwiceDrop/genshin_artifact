//! Personal damage experiments always rebuild the panel of the proposed gear.
mod curve;
mod dynamic;
mod evaluator;
mod optimizer;
mod rolls;
use crate::{
    equipment::Loadout,
    hit::Bound,
    input::{Input, Skill},
    panel::{Panel, Piece},
    timeline::Element,
    Failure, Result, SearchControl, SearchProgress,
};
pub(crate) use curve::{bonus_per_stat, Curve};
pub(crate) use dynamic::Dynamic;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

struct SkillScore {
    loadout: Loadout,
    hit: Bound,
}
impl SkillScore {
    fn bind(
        input: &Input,
        skill: &Skill,
        reaction: &str,
        infusion: Option<Element>,
    ) -> Result<Self> {
        let loadout = Loadout::prepare(input, false)?;
        let hit = Bound::bind_with_infusion(input, skill, reaction, infusion)?;
        let kind = match &hit {
            Bound::Specific(h) => h.kind,
            Bound::Catalog(h) => h.kind,
        };
        if matches!(kind, "heal" | "shield") {
            return Err(Failure::new(
                "input",
                "skill",
                "当前技能为治疗／护盾，请使用喵喵评分或选择伤害目标",
            ));
        }
        Ok(Self { loadout, hit })
    }
    fn evaluate(&self, gear: &[&Piece]) -> Result<(f64, Panel)> {
        let p = self.loadout.equip(gear, None)?;
        let damage = self.hit.calculate(&p)?.expectation;
        Ok((damage, p))
    }
}

fn totals(p: &Panel) -> Value {
    let mut panel = p.describe("");
    panel
        .as_object_mut()
        .expect("panel object")
        .retain(|_, v| v.is_number());
    panel
}
