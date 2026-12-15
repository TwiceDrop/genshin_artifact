//! Display projections for a single loadout. Only mode-appropriate reactions
//! are bound. Errors in individual hits keep their original field and stage.
mod builds;
use crate::{
    branches,
    equipment::Loadout,
    hit::{Bound, Branch},
    input::{Input, Skill},
    panel::{pieces, Panel, Stat::*},
    skills,
    timeline::Element,
    transformative, Result,
};
pub(crate) use builds::BuildPreviews;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn load(input: &Input, trace: bool) -> Result<Panel> {
    let gear = pieces(&input.artifacts)?;
    Loadout::prepare(input, trace)?.equip(&gear.iter().collect::<Vec<_>>(), None)
}

pub(crate) fn attributes(input: &Input) -> Result<Value> {
    Ok(composition(input, &load(input, true)?))
}

fn composition(input: &Input, p: &Panel) -> Value {
    let mut output = BTreeMap::<&str, BTreeMap<&str, f64>>::new();
    for key in [
        "atk",
        "def",
        "hp",
        "healing_bonus",
        "elemental_mastery",
        "recharge",
        "shield_strength",
        "critical",
        "critical_damage",
        "bonus_hydro",
        "bonus_anemo",
        "bonus_geo",
        "bonus_dendro",
        "bonus_electro",
        "bonus_pyro",
        "bonus_physical",
        "bonus_cryo",
    ] {
        output.insert(key, BTreeMap::new());
    }
    for entry in p.sources.as_ref().expect("traced panel") {
        let source = match (entry.stat, entry.source.as_str()) {
            (ATKBase, s) if s == input.weapon.name => "武器基础攻击",
            (ATKBase, _) => "角色基础攻击",
            (HPBase, _) => "角色基础生命",
            (DEFBase, _) => "角色基础防御",
            (_, "base") => "初始值",
            (_, s) if s.starts_with("artifact/") => "圣遗物词条",
            (_, s) => s,
        };
        let (key, scale) = match entry.stat {
            HPBase | HPFixed => ("hp", 1.),
            HPPercentage => ("hp", p[HPBase]),
            ATKBase | ATKFixed | ATKFromSecondaryConversion => ("atk", 1.),
            ATKPercentage => ("atk", p[ATKBase]),
            DEFBase | DEFFixed => ("def", 1.),
            DEFPercentage => ("def", p[DEFBase]),
            CriticalRate => ("critical", 1.),
            CriticalDamage => ("critical_damage", 1.),
            ElementalMastery | ElementalMasteryExtra => ("elemental_mastery", 1.),
            Recharge => ("recharge", 1.),
            HealingBonus => ("healing_bonus", 1.),
            ShieldStrength => ("shield_strength", 1.),
            HydroBonus => ("bonus_hydro", 1.),
            PyroBonus => ("bonus_pyro", 1.),
            CryoBonus => ("bonus_cryo", 1.),
            AnemoBonus => ("bonus_anemo", 1.),
            ElectroBonus => ("bonus_electro", 1.),
            GeoBonus => ("bonus_geo", 1.),
            DendroBonus => ("bonus_dendro", 1.),
            PhysicalBonus => ("bonus_physical", 1.),
            _ => continue,
        };
        *output.entry(key).or_default().entry(source).or_default() += entry.amount * scale;
    }
    json!(output)
}

type Bindings = Vec<(&'static str, Bound)>;
fn bindings(input: &Input, skill: &Skill, infusion: Option<Element>) -> Result<Bindings> {
    let c = &input.character;
    let mut results = Vec::new();
    let mut add = |branch: &'static str| -> Result<()> {
        let hit = Bound::bind_with_infusion(input, skill, branch, infusion)?;
        results.push((branch, hit));
        Ok(())
    };
    if branches::supports(&c.name) {
        if let Some(branch) = branches::preview(c, skill.index)? {
            add(branch)?
        }
    } else {
        for branch in skills::direct_branches(&c.name, skill.index)? {
            add(branch)?
        }
    }
    if results.is_empty() {
        let normal = Bound::bind_with_infusion(input, skill, "normal", infusion)?;
        let (element, kind) = match &normal {
            Bound::Catalog(h) => (h.element, h.kind),
            Bound::Specific(h) => (h.element, h.kind),
        };
        results.push(("normal", normal));
        for branch in ["melt", "vaporize", "spread", "aggravate"] {
            if Branch::parse(branch)?.allowed(element, kind == "damage") {
                let hit = Bound::bind_with_infusion(input, skill, branch, infusion)?;
                results.push((branch, hit));
            }
        }
    }
    Ok(results)
}

fn branches_for(
    input: &Input,
    skill: &Skill,
    infusion: Option<Element>,
    panel: &Panel,
) -> Result<Value> {
    let results = bindings(input, skill, infusion)?
        .into_iter()
        .map(|(branch, hit)| hit.describe(panel, branch, &input.character.name))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"results":results}))
}

pub(crate) fn single(input: &Input, skill: &Skill, infusion: Option<Element>) -> Result<Value> {
    branches_for(input, skill, infusion, &load(input, false)?)
}

/// Share a panel across the full selector. One locked constellation does
/// not prevent inspecting the rest of the character's skills.
pub(crate) fn preview(input: &Input, skills: &[Skill], infusion: Option<Element>) -> Result<Value> {
    let mut panel = load(input, true)?;
    let attributes = composition(input, &panel);
    panel.sources = None;
    let mut analyses = Vec::with_capacity(skills.len());
    for skill in skills {
        analyses.push(match branches_for(input, skill, infusion, &panel) {
            Ok(v) => v,
            Err(error) => json!({"error":error}),
        });
    }
    Ok(
        json!({"attributes":attributes,"analyses":analyses,"transformative":transformative::with_panel(input,&panel)?}),
    )
}
