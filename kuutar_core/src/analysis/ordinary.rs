use super::*;
use crate::timeline::{amplification, ManualReaction};

// Project only terms used by Hit::factors_and_bonus for this contact. The search
// path never asks for a trace, and skill adjustments do not mutate the panel.
pub(super) fn attach(
    detail: &mut Value,
    input: &Input,
    p: &Panel,
    sources: &[Contribution],
    bound: &Bound,
    branch: &str,
) -> Result<()> {
    let ((hit, adj, fixed_atk), [atk, hp, def, em]) = match bound {
        Bound::Catalog(h) => (h.ordinary_parts(p), h.team_ratios()),
        Bound::Specific(h) => (h.ordinary_parts(), h.team_ratios()),
    };
    let d = hit.def;
    let mut groups = sources_by_stat(input, p, sources, Some((branch, d.element)));
    let mut add = |key: &str, name: &str, value: f64| {
        if value != 0. {
            let slot = &mut groups[key][name];
            *slot = json!(slot.as_f64().unwrap_or_default() + value);
        }
    };
    for (key, value) in [
        ("atk_ratio", atk),
        ("hp_ratio", hp),
        ("def_ratio", def),
        ("em_ratio", em),
    ] {
        add(key, "技能倍率", value);
    }
    let owner = input.character.name.as_str();
    for (key, value) in [
        ("scaling_extra", adj.scaling - (hp * p[HP] + def * p[DEF])),
        ("fixed", d.fixed + adj.flat),
        ("fixed_atk_ratio", fixed_atk),
        ("bonus", adj.bonus),
        ("critical", adj.critical_rate),
        ("critical_damage", adj.critical_damage),
        ("def_minus", adj.def_minus),
        ("penetration", adj.def_penetration),
        ("res_minus", adj.res_minus),
        ("final_bonus", adj.final_bonus),
    ] {
        add(key, owner, value);
    }
    add("enemy_resistance", "基础抗性", hit.target_res);
    let category = hit.category_keys()?;
    let impact = d.category == BonusPlungingAttack && matches!(d.name, "Plunging2" | "Plunging3");
    let element_bonus = crate::panel::elements(d.element).0;
    let reaction = match hit.branch {
        Branch::Normal => None,
        Branch::Melt => Some((
            EnhanceMelt,
            amplification(ManualReaction::Melt, d.element, 0., 0.).unwrap(),
        )),
        Branch::Vaporize => Some((
            EnhanceVaporize,
            amplification(ManualReaction::Vaporize, d.element, 0., 0.).unwrap(),
        )),
        Branch::Spread => Some((
            EnhanceSpread,
            crate::reaction::level_base(hit.owner_level as u8) * 1.25,
        )),
        Branch::Aggravate => Some((
            EnhanceAggravate,
            crate::reaction::level_base(hit.owner_level as u8) * 1.15,
        )),
    };
    if let Some((_, base)) = reaction {
        add("reaction_base", "反应基础系数", base);
    }
    for entry in sources {
        let key = match entry.stat {
            BonusBase => "bonus",
            s if s == d.category || s == element_bonus => "bonus",
            BonusNormalAndElemental
                if d.element != Element::Physical && d.category == BonusNormalAttack =>
            {
                "bonus"
            }
            BonusPlungingImpact if impact => "bonus",
            ExtraDmgPlungingAttackLowHigh if impact => "fixed",
            ExtraDmgBase => "fixed",
            s if s == hit.element_flat() => "fixed",
            s if category.is_some_and(|c| s == c.0) => "atk_ratio",
            s if category.is_some_and(|c| s == c.1) => "fixed",
            s if category.is_some_and(|c| s == c.2) => "critical",
            s if category.is_some_and(|c| s == c.3) => "critical_damage",
            HPRatioNormalAttack if d.category == BonusNormalAttack => "hp_ratio",
            DEFRatioNormalAttack if d.category == BonusNormalAttack => "def_ratio",
            DEFRatioChargedAttack if d.category == BonusChargedAttack => "def_ratio",
            DEFRatioElementalSkill if d.category == BonusElementalSkill => "def_ratio",
            IndependentBaseMultiplier => "base_bonus",
            FinalDamageMultiplier => "final_multiplier",
            DefMinus => "def_minus",
            DefPenetration => "penetration",
            s if reaction.is_some_and(|(stat, _)| s == stat) => "reaction_bonus",
            _ => continue,
        };
        add(key, source_name(input, entry), entry.amount);
    }
    detail["sources"] = groups;
    detail["owner_level"] = json!(hit.owner_level);
    detail["target_level"] = json!(hit.target_level);
    Ok(())
}
