use crate::{
    input::{Config, Input},
    panel::{Panel, Stat::*},
    Failure, Result,
};
use std::collections::HashSet;

pub fn apply(input: &Input, panel: &mut Panel) -> Result<()> {
    let recipient = &input.character.name;
    let mut seen = HashSet::new();
    for (i, b) in input.buffs.iter().enumerate() {
        let name = b.name.as_str();
        if b.lock == Some(true)
            || b.config[name]["active"] == false
            || b.recipient.as_ref().is_some_and(|r| r != recipient)
        {
            continue;
        }
        let source = b.source.as_deref().unwrap_or(name);
        let path = format!("buffs[{i}].config");
        let cfg = |keys: &[&str]| Config::read(&b.config, name, &path, keys);
        let mut add = |stat, x| panel.add(source, stat, x);
        match name {
            "IndependentDamageMultiplier"
            | "MoonReactionDamageMultiplier"
            | "StellarSwirlDamageMultiplier" => {
                if !seen.insert(name) {
                    continue;
                }
                let stat = match name {
                    "IndependentDamageMultiplier" => IndependentBaseMultiplier,
                    "StellarSwirlDamageMultiplier" => StellarSwirlIndependentBaseMultiplier,
                    _ => MoonReactionDamageMultiplier,
                };
                let config = if stat == IndependentBaseMultiplier {
                    cfg(&["p", "scope", "active"])?
                } else {
                    cfg(&["p", "active"])?
                };
                if let Some(scope) = config.fields.get("scope") {
                    if scope != 0 && scope != "ordinary" {
                        return Err(Failure::unsupported(format!("{path}.{name}.scope"), scope));
                    }
                }
                let pct = if config.fields.contains_key("p") {
                    config.number("p")?
                } else {
                    100.
                };
                add(stat, pct / 100. - 1.);
            }
            "StellarConductBaseMultiplier" => {
                add(
                    StellarConductBaseMultiplier,
                    cfg(&["value", "active"])?.number("value")?,
                );
            }
            "EnhanceMoonReaction"
            | "ElevateMoonbloom"
            | "CriticalMoonReaction"
            | "CriticalDamageMoonReaction" => {
                let key = match name {
                    "EnhanceMoonReaction" => EnhanceMoonReaction,
                    "ElevateMoonbloom" => ElevateMoonbloom,
                    "CriticalMoonReaction" => CriticalMoonReaction,
                    _ => CriticalDamageMoonReaction,
                };
                add(key, cfg(&["p", "active"])?.number("p")? / 100.);
            }
            "BaseDmg" | "ElementalMastery" | "ATKFixed" | "HPFixed" | "DEFFixed" => {
                let key = if name == "BaseDmg" {
                    ExtraDmgBase
                } else {
                    crate::panel::affix(name)?
                };
                add(key, cfg(&["value", "active"])?.number("value")?);
            }
            "CustomBonus" | "ShieldStrength" | "DEFMinus" | "DefPenetration" | "ResMinus"
            | "ATKPercentage" | "DEFPercentage" | "HPPercentage" | "Critical"
            | "CriticalDamage" | "Recharge" | "HealingBonus" => {
                let key = match name {
                    "CustomBonus" => BonusBase,
                    "ShieldStrength" => ShieldStrength,
                    "DEFMinus" => DefMinus,
                    "DefPenetration" => DefPenetration,
                    "ResMinus" => ResMinusBase,
                    "Critical" => CriticalRate,
                    _ => crate::panel::affix(name)?,
                };
                add(key, cfg(&["p", "active"])?.number("p")? / 100.);
            }
            _ if crate::effects::has_rule(name) => {
                if seen.insert(name) {
                    crate::effects::apply(b, input, panel)
                        .map_err(|e| e.at(format!("{path}.{name}")))?;
                }
            }
            _ => return Err(Failure::unsupported(format!("buffs[{i}].name"), name)),
        }
    }
    Ok(())
}
