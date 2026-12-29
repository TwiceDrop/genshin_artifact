//! Manual sources. A supplied source stat belongs to the donor. Gates on the
//! recipient still apply. Rotation triggers are evaluated separately.
mod support;
use crate::{
    effects,
    input::{Buff, Input},
    panel::{elements, Panel, Stat, Stat::*},
    Failure, Result,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub(crate) fn selected(b: &Buff, recipient: &str) -> bool {
    b.lock != Some(true)
        && b.config[&b.name]["active"] != false
        && b.recipient.as_ref().is_none_or(|r| r == recipient)
}

// Match the shared selector before schema defaults erase the distinction
// between automatic (missing mode) and an explicit zero.
pub(crate) fn moon_override(input: &Input) -> Option<f64> {
    input.buffs.iter().find_map(|b| {
        if !matches!(b.name.as_str(), "SpinMoonSerenade" | "RealmMirrorNight")
            || !selected(b, &input.character.name)
        {
            return None;
        }
        let raw = &b.config[&b.name];
        let mode = raw["mode"].as_f64()?;
        // Legacy zero with a rate only suppresses the donor's mastery.
        if raw["effect_active"] == false || (mode == 0. && raw.get("rate").is_some()) {
            return None;
        }
        Some(mode)
    })
}

fn repeatable(name: &str) -> bool {
    matches!(
        name,
        "CustomMoonReactionBase"
            | "CustomStellarReactionBase"
            | "IncomingHealingBonus"
            | "ExtraDmgMoonReaction"
            | "ExtraDmgStellarReaction"
            | "EnhanceOrdinaryReaction"
            | "CustomElementalBonus"
            | "EnhanceStellarGlimmerReaction"
            | "ElevateStellarGlimmerReaction"
            | "EnhanceMoonReaction"
            | "ATKPercentage"
            | "DEFPercentage"
            | "HPPercentage"
            | "ATKFixed"
            | "DEFFixed"
            | "HPFixed"
            | "Critical"
            | "CriticalDamage"
            | "CustomBonus"
            | "ElementalMastery"
            | "Recharge"
            | "DEFMinus"
            | "ResMinus"
            | "HealingBonus"
            | "BaseDmg"
            | "ShieldStrength"
            | "DefPenetration"
            | "SpinMoonSerenade"
            | "RealmMirrorNight"
    )
}

// Already included in the base panel. A four-piece candidate can only
// increase the same party effect, never stack a second copy of it.
#[derive(Default)]
pub(crate) struct SharedSets(HashMap<(&'static str, Stat), f64>);

impl SharedSets {
    // One maximum per stat, including the recipient's own active weapon.
    pub(crate) fn movement(&mut self, panel: &mut Panel, source: &str, name: &str, factor: f64) {
        let mut grant = |stat, base| {
            panel.add(
                source,
                stat,
                self.claim("MillennialMovement", stat, base * factor),
            )
        };
        grant(ATKPercentage, 0.20);
        match name {
            "FreedomSworn" => {
                for stat in [BonusNormalAttack, BonusChargedAttack, BonusPlungingAttack] {
                    grant(stat, 0.16);
                }
            }
            "SongOfBrokenPines" => grant(SpeedNormalAttack, 0.12),
            "ElegyOfTheEnd" => grant(ElementalMastery, 100.),
            _ => unreachable!(),
        }
    }

    fn combined(set: &str, previous: f64, amount: f64) -> f64 {
        if set == "SongOfDaysPast" {
            // Multiple healers share one record, capped at 15,000 HP.
            (previous + amount).min(15000. * 0.08)
        } else {
            previous.max(amount)
        }
    }

    fn claim(&mut self, set: &'static str, stat: Stat, amount: f64) -> f64 {
        let applied = self.0.entry((set, stat)).or_default();
        let previous = *applied;
        *applied = Self::combined(set, previous, amount);
        *applied - previous
    }

    pub(crate) fn additional(&self, set: &'static str, stat: Stat, amount: f64) -> f64 {
        match self.0.get(&(set, stat)) {
            Some(&applied) => Self::combined(set, applied, amount) - applied,
            None => amount,
        }
    }
}

pub(crate) fn apply(
    input: &Input,
    panel: &mut Panel,
    mut shared: SharedSets,
) -> Result<SharedSets> {
    let who = &input.character.name;
    let mut seen = HashSet::new();
    let mut anastasya = None;
    let mut field = None;
    // Where multiple sources declare the same lunar weapon retain the
    // strongest active contribution. A disabled effect is not a claim.
    let mut lunar: [Option<(&Buff, Value, f64)>; 3] = [None, None, None];
    for (i, b) in input.buffs.iter().enumerate() {
        if !selected(b, who) {
            continue;
        }
        let name = b.name.as_str();
        let path = format!("buffs[{i}].config.{name}");
        let source = b.source.as_deref().unwrap_or(name);
        if let Some(slot) = [
            "NightweaversLookingGlass",
            "GoldenFrostboundOath",
            "FracturedHalo",
        ]
        .iter()
        .position(|v| *v == name)
        {
            let cfg = effects::parameters(b).map_err(|e| e.at(&path))?;
            let strength = support::lunar_strength(name, &cfg);
            if lunar[slot].as_ref().is_none_or(|x| x.2 < strength) {
                lunar[slot] = Some((b, cfg, strength));
            }
            continue;
        }
        // Separate copies of these weapons stack. Linked duplicates carry the same source.
        if matches!(
            name,
            "AThousandFloatingDreams"
                | "XiphosMoonlight"
                | "MakhairaAquamarine"
                | "WanderingEvenstar"
        ) {
            if let Some(id) = b.source.as_deref() {
                if !seen.insert((name, Some(id))) {
                    continue;
                }
            }
        } else if !repeatable(name)
            && support::shared_set(name).is_none()
            && !seen.insert((name, None))
        {
            continue;
        }
        if effects::has_rule(name) {
            effects::apply(b, input, panel).map_err(|e| e.at(path))?;
            continue;
        }
        let cfg = effects::parameters(b).map_err(|e| e.at(&path))?;
        if name == "AnastasyaA4" {
            anastasya = Some(source);
            continue;
        }
        if name == "ResonancePolestarField" {
            field = Some((
                source,
                cfg["stacks"].as_f64().expect("normalized field count") as u8,
            ));
            continue;
        }
        apply_manual(b, &cfg, input, panel, &mut shared).map_err(|e| e.at(path))?;
    }
    for (b, cfg, _) in lunar.into_iter().flatten() {
        apply_manual(b, &cfg, input, panel, &mut shared)?;
    }
    if who == "Mitya" {
        field = crate::branches::mitya_polestar(&input.character, panel, field)?;
    }
    if let Some((source, stacks)) = field {
        let bonus = crate::special::element_bonus(stacks);
        panel.add(source, CryoBonus, bonus);
        panel.add(source, ElectroBonus, bonus);
        panel.add(source, ResMinusPhysical, 0.4);
        panel.add(
            source,
            StellarConductBaseMultiplier,
            crate::special::conduct_coefficient(stacks, false) - 1.,
        );
    }
    if let Some(source) = anastasya {
        let own = who == "Anastasya";
        if (!own || input.character.talent2()) && field.is_some_and(|(_, n)| n > 0 && n < 12) {
            panel.add(source, StellarConductBaseMultiplier, 0.05);
        }
        if !own {
            panel.add(
                source,
                StellarSwirlIndependentBaseMultiplier,
                0.1 * (1. + panel[StellarSwirlIndependentBaseMultiplier]),
            );
        }
    }
    Ok(shared)
}

fn apply_manual(
    b: &Buff,
    cfg: &Value,
    input: &Input,
    panel: &mut Panel,
    shared: &mut SharedSets,
) -> Result<()> {
    let name = b.name.as_str();
    let source = b.source.as_deref().unwrap_or(name);
    let mut add = |k, v| panel.add(source, k, v);
    // Keys and types are checked against the editor schema before dispatch.
    let n = |k: &str| cfg[k].as_f64().expect("numeric buff field");
    let pct = || n("p") / 100.;
    let element = || {
        serde_json::from_value(cfg["element"].clone())
            .map_err(|_| Failure::unsupported("element", &cfg["element"]))
    };
    match name {
        "IndependentDamageMultiplier"
        | "StellarConductDamageMultiplier"
        | "FinalDamageMultiplier"
        | "StellarSwirlDamageMultiplier"
        | "MoonReactionDamageMultiplier" => {
            let key = match name {
                "IndependentDamageMultiplier" => IndependentBaseMultiplier,
                "FinalDamageMultiplier" => FinalDamageMultiplier,
                "StellarConductDamageMultiplier" => StellarConductIndependentBaseMultiplier,
                "StellarSwirlDamageMultiplier" => StellarSwirlIndependentBaseMultiplier,
                _ => MoonReactionDamageMultiplier,
            };
            if pct() < 0. {
                return Err(Failure::unsupported("p", n("p")));
            }
            add(key, pct() - 1.);
        }
        "CustomMoonReactionBase" => add(
            [
                EnhanceMoonelectroBase,
                EnhanceMoonCrystallizeBase,
                EnhanceMoonbloomBase,
            ][n("reaction") as usize],
            pct(),
        ),
        "CustomStellarReactionBase" => add(
            [StellarConductBaseBonus, StellarSwirlBaseBonus][n("reaction") as usize],
            pct(),
        ),
        "EnhanceOrdinaryReaction" => {
            for stat in [
                EnhanceMelt, EnhanceVaporize, EnhanceAggravate, EnhanceSpread,
                EnhanceOverload, EnhanceElectroCharged, EnhanceSuperconduct, EnhanceSwirl,
                EnhanceShatter, EnhanceBurning, EnhanceBloom, EnhanceHyperbloom, EnhanceBurgeon,
            ] {
                add(stat, pct());
            }
        }
        "EnhanceStellarGlimmerReaction" => {
            add(StellarSwirlBonus, pct());
            add(EnhanceStellarSuperconduct, pct());
        }
        "ElevateStellarGlimmerReaction" => {
            add(StellarSwirlElevation, pct());
            add(StellarConductElevation, pct());
        }
        "CustomElementalBonus" => add(elements(element()?).0, pct()),
        "StellarConductBaseMultiplier" => add(StellarConductBaseMultiplier, n("value")),
        "ElementalMastery" | "ATKFixed" | "HPFixed" | "DEFFixed" => {
            add(crate::panel::affix(name)?, n("value"))
        }
        "BaseDmg" => add(ExtraDmgBase, n("value")),
        "ExtraDmgMoonReaction" => add(ExtraDmgMoonReaction, n("value")),
        "ExtraDmgStellarReaction" => {
            add(StellarSwirlFlat, n("value"));
            add(StellarConductFlat, n("value"));
        }
        "IncomingHealingBonus" => add(TargetIncomingHealingBonus, pct()),
        "EnhanceMoonReaction"
        | "ElevateMoonbloom"
        | "ElevateMoonCrystallize"
        | "ElevateMoonelectro"
        | "CriticalMoonReaction"
        | "CriticalDamageMoonReaction"
        | "CustomBonus"
        | "DEFMinus"
        | "ResMinus"
        | "ATKPercentage"
        | "DEFPercentage"
        | "HPPercentage"
        | "Critical"
        | "CriticalDamage"
        | "Recharge"
        | "ShieldStrength"
        | "DefPenetration"
        | "HealingBonus" => {
            let key = match name {
                "CustomBonus" => BonusBase,
                "DEFMinus" => DefMinus,
                "ResMinus" => ResMinusBase,
                "Critical" => CriticalRate,
                _ => effects::stat(name)?,
            };
            add(key, pct());
        }
        "ResonancePyro2" => add(ATKPercentage, 0.25),
        "ResonanceHydro2" => add(HPPercentage, 0.25),
        "ResonanceCryo2" => add(CriticalAttacking, 0.15 * n("rate")),
        "ResonanceGeo2" => {
            add(ShieldStrength, 0.15);
            add(BonusBase, 0.15 * n("rate1"));
            add(ResMinusGeo, 0.2 * n("rate2"));
        }
        "ResonanceDendro2" => add(ElementalMastery, 50. + 30. * n("rate1") + 20. * n("rate2")),
        "ResonanceMoonOmen" => {
            use crate::timeline::Element::*;
            let rate = match element()? {
                Pyro | Electro | Cryo => 0.00009,
                Hydro => 0.000006,
                Anemo | Dendro => 0.000225,
                Geo => 0.0001,
                Physical => return Err(Failure::unsupported("element", "Physical")),
            };
            add(EnhanceMoonReaction, (rate * n("value")).min(0.36));
        }
        _ => support::apply(input, b, cfg, panel, shared)?,
    }
    Ok(())
}
