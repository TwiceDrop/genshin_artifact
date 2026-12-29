//! Display projections for a single loadout. Only mode-appropriate reactions
//! are bound. Errors in individual hits keep their original field and stage.
mod builds;
mod ordinary;
use crate::{
    branches,
    equipment::Loadout,
    hit::{Bound, Branch},
    input::{Input, Skill},
    panel::{pieces, Contribution, Panel, Stat::*},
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
    sources_by_stat(input, p, p.sources.as_ref().expect("traced panel"), None)
}

fn source_name<'a>(input: &Input, entry: &'a Contribution) -> &'a str {
    match (entry.stat, entry.source.as_str()) {
        (ATKBase, s) if s == input.weapon.name => "武器基础攻击",
        (ATKBase, _) => "角色基础攻击",
        (HPBase, _) => "角色基础生命",
        (DEFBase, _) => "角色基础防御",
        (_, "base") => "初始值",
        (_, s) if s.starts_with("artifact/") => "圣遗物词条",
        (_, s) => s,
    }
}

fn sources_by_stat(
    input: &Input,
    p: &Panel,
    sources: &[Contribution],
    reaction: Option<(&str, Element)>,
) -> Value {
    let direct = reaction.is_some();
    let lunar = reaction.is_some_and(|(key, _)| key.starts_with("direct_moon"));
    let crit = reaction.map(|(_, e)| Panel::crit_stats(e));
    let shred = reaction.map(|(_, e)| crate::panel::elements(e).1);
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
    for entry in sources {
        let source = source_name(input, entry);
        let (key, scale) = match entry.stat {
            HPBase | HPFixed => ("hp", 1.),
            HPPercentage => ("hp", p[HPBase]),
            ATKBase | ATKFixed | ATKFromSecondaryConversion => ("atk", 1.),
            ATKPercentage => ("atk", p[ATKBase]),
            DEFBase | DEFFixed => ("def", 1.),
            DEFPercentage => ("def", p[DEFBase]),
            CriticalRate => ("critical", 1.),
            CriticalDamage => ("critical_damage", 1.),
            CriticalAttacking if direct => ("critical", 1.),
            stat if crit.is_some_and(|(cr, _)| cr == stat) => ("critical", 1.),
            stat if crit.is_some_and(|(_, cd)| cd == stat) => ("critical_damage", 1.),
            ResMinusBase if direct => ("res_minus", 1.),
            stat if shred == Some(stat) => ("res_minus", 1.),
            CriticalMoonReaction if lunar => ("critical_moon_reaction", 1.),
            CriticalDamageMoonReaction if lunar => ("critical_damage_moon_reaction", 1.),
            EnhanceMoonReaction if lunar => ("enhance_moon_reaction_compose", 1.),
            MoonReactionDamageMultiplier if lunar => ("moon_reaction_damage_multiplier", 1.),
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
            stat => {
                let Some((branch, element)) = reaction else {
                    continue;
                };
                let Some(key) = direct_source_key(branch, element, stat) else {
                    continue;
                };
                (key, 1.)
            }
        };
        *output.entry(key).or_default().entry(source).or_default() += entry.amount * scale;
    }
    if direct {
        output.retain(|key, _| {
            !key.starts_with("bonus_")
                && !matches!(*key, "healing_bonus" | "recharge" | "shield_strength")
        });
    }
    json!(output)
}

// Only contributions consumed by this reaction and damage element belong in its editable breakdown.
fn direct_source_key(
    branch: &str,
    element: Element,
    stat: crate::panel::Stat,
) -> Option<&'static str> {
    Some(match (branch, stat) {
        (key, FinalDamageMultiplier) if key.starts_with("direct_") => "final_multiplier",
        ("direct_moonbloom", CriticalMoonbloom) => "critical_moonbloom",
        ("direct_moonbloom", CriticalDamageMoonbloom) => "critical_damage_moonbloom",
        ("direct_moonbloom", EnhanceMoonbloomBase) => "moonbloom_base_compose",
        ("direct_moonbloom", EnhanceMoonbloom) => "direct_moonbloom_compose",
        ("direct_moonbloom", ExtraDmgMoonbloom | ExtraDmgMoonReaction) => "moonbloom_extra_fixed",
        ("direct_moonbloom", ElevateMoonbloom) => "elevate_moonbloom_compose",
        ("direct_moonelectro", ExtraDmgMoonReaction) => "moonelectro_extra_fixed",
        ("direct_moonelectro", EnhanceMoonelectroBase) => "moonelectro_base_compose",
        ("direct_moonelectro", EnhanceMoonelectro) => "direct_moonelectro_compose",
        ("direct_moonelectro", CriticalMoonelectro) => "critical_moonelectro",
        ("direct_moonelectro", CriticalDamageMoonelectro) => "direct_moonelectro_critical_damage",
        ("direct_moonelectro", ElevateMoonelectro) => "elevate_moonelectro_compose",
        ("direct_mooncrystallize", EnhanceMoonCrystallizeBase) => "mooncrystallize_base_compose",
        ("direct_mooncrystallize", EnhanceMoonCrystallize) => "direct_mooncrystallize_compose",
        ("direct_mooncrystallize", ExtraDmgMoonCrystallize | ExtraDmgMoonReaction) => "mooncrystallize_extra_fixed",
        ("direct_mooncrystallize", ExtraDmgDirectMoonCrystallize) => {
            "direct_mooncrystallize_extra_fixed"
        }
        ("direct_mooncrystallize", ElevateMoonCrystallize) => "elevate_mooncrystallize_compose",
        ("direct_stellarswirl", StellarSwirlBaseBonus) => "base_bonus",
        ("direct_stellarswirl", StellarSwirlBonus) => "bonus",
        ("direct_stellarswirl", StellarSwirlFlat) => "flat",
        ("direct_stellarswirl", StellarSwirlCritRate) => "reaction_critical",
        ("direct_stellarswirl", StellarSwirlCritDamage) => "reaction_critical_damage",
        ("direct_stellarswirl", StellarSwirlCritDamageHydroCryo)
            if matches!(element, Element::Cryo | Element::Hydro) =>
        {
            "reaction_critical_damage"
        }
        ("direct_stellarswirl", StellarSwirlElevation) => "elevation",
        ("direct_stellarswirl", StellarSwirlIndependentBaseMultiplier) => "independent",
        ("direct_stellarconduct", StellarConductIndependentBaseMultiplier) => "independent",
        ("direct_stellarconduct", StellarConductBaseBonus) => "base_bonus",
        ("direct_stellarconduct", EnhanceStellarSuperconduct) => "bonus",
        ("direct_stellarconduct", StellarConductFlat) => "flat",
        ("direct_stellarconduct", StellarConductFlatCryo) if element == Element::Cryo => "flat",
        ("direct_stellarconduct", StellarConductFlatElectro) if element == Element::Electro => {
            "flat"
        }
        ("direct_stellarconduct", StellarConductCritRate) => "reaction_critical",
        ("direct_stellarconduct", StellarConductCritDamage) => "reaction_critical_damage",
        ("direct_stellarconduct", StellarConductCritDamageCryo) if element == Element::Cryo => {
            "reaction_critical_damage"
        }
        ("direct_stellarconduct", StellarConductCritDamageElectro)
            if element == Element::Electro =>
        {
            "reaction_critical_damage"
        }
        ("direct_stellarconduct", StellarConductElevation) => "elevation",
        ("direct_stellarconduct", StellarConductBaseMultiplier) => "base_multiplier",
        _ => return None,
    })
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

// Both views project the already-bound hit against its actual panel. Rebinding
// from the profile here would lose the rotation's snapshots and target effects.
pub(crate) fn describe_hit(
    input: &Input,
    index: usize,
    panel: &Panel,
    sources: &[Contribution],
    hit: &Bound,
    branch: &str,
) -> Result<(crate::special::Damage, Value)> {
    let (damage, mut row) = hit.describe_with_damage(panel, branch, &input.character.name)?;
    if branch.starts_with("direct_") {
        let element = match hit {
            Bound::Catalog(h) => h.element,
            Bound::Specific(h) => h.element,
        };
        let detail = &mut row["detail"];
        detail["sources"] = sources_by_stat(input, panel, sources, Some((branch, element)));
        detail["enemy_resistance"] = json!(input.resistance(element));
        if branch == "direct_moonbloom" && matches!(hit, Bound::Catalog(_)) {
            let (ratio, c1, veil) = skills::moonbloom_ratios(&input.character, index)?;
            detail["ratio"] = json!(ratio);
            detail["c1_ratio"] = json!(c1);
            detail["veil"] = json!(veil);
        }
    } else if row["kind"] == "damage" {
        ordinary::attach(&mut row["detail"], input, panel, sources, hit, branch)?;
    }
    Ok((damage, row))
}

fn branches_for(
    input: &Input,
    skill: &Skill,
    infusion: Option<Element>,
    panel: &Panel,
    sources: &[Contribution],
) -> Result<Value> {
    let results = bindings(input, skill, infusion)?
        .into_iter()
        .map(|(branch, hit)| {
            describe_hit(input, skill.index, panel, sources, &hit, branch).map(|(_, row)| row)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"results":results}))
}

pub(crate) fn single(input: &Input, skill: &Skill, infusion: Option<Element>) -> Result<Value> {
    let mut panel = load(input, true)?;
    let sources = panel.sources.take().expect("traced panel");
    branches_for(input, skill, infusion, &panel, &sources)
}

/// Share a panel across the full selector. One locked constellation does
/// not prevent inspecting the rest of the character's skills.
pub(crate) fn preview(input: &Input, skills: &[Skill], infusion: Option<Element>) -> Result<Value> {
    let mut panel = load(input, true)?;
    let attributes = composition(input, &panel);
    let sources = panel.sources.take().expect("traced panel");
    let mut analyses = Vec::with_capacity(skills.len());
    for skill in skills {
        analyses.push(
            match branches_for(input, skill, infusion, &panel, &sources) {
                Ok(v) => v,
                Err(error) => json!({"error":error}),
            },
        );
    }
    Ok(
        json!({"attributes":attributes,"analyses":analyses,"transformative":transformative::with_panel(input,&panel)?}),
    )
}
