use crate::{error::finite, input::*, timeline::Element, Failure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::ops::Index;

/// External affix names and internal effect slots are different sets. Only
/// the names in affix() may come from an artifact or a weapon substat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stat {
    HPBase,
    HPPercentage,
    HPFixed,
    HP,
    ATKBase,
    ATKPercentage,
    ATKFixed,
    ATK,
    ATKFromSecondaryConversion,
    DEFBase,
    DEFPercentage,
    DEFFixed,
    DEF,
    ElementalMastery,
    ElementalMasteryExtra,
    ReactionMastery,
    Recharge,
    CriticalRate,
    CriticalDamage,
    HealingBonus,
    IncomingHealingBonus,
    ShieldStrength,
    PyroBonus,
    CryoBonus,
    HydroBonus,
    ElectroBonus,
    GeoBonus,
    AnemoBonus,
    DendroBonus,
    PhysicalBonus,
    ResMinusPyro,
    ResMinusCryo,
    ResMinusHydro,
    ResMinusElectro,
    ResMinusGeo,
    ResMinusAnemo,
    ResMinusDendro,
    ResMinusPhysical,
    ResMinusBase,
    DefMinus,
    DefPenetration,
    BonusBase,
    BonusOther,
    BonusNormalAttack,
    BonusChargedAttack,
    BonusPlungingAttack,
    BonusPlungingImpact,
    BonusNormalAndElemental,
    BonusElementalSkill,
    BonusElementalBurst,
    CriticalElementalBurst,
    IndependentBaseMultiplier,
    FinalDamageMultiplier,
    // The recipient of a single healing preview can differ from the skill owner.
    TargetIncomingHealingBonus,
    ExtraDmgMoonReaction,
    StellarConductIndependentBaseMultiplier,
    ExtraDmgBase,
    ExtraDmgPlungingAttackLowHigh,
    ExtraDmgElectro,
    ExtraDmgPyro,
    ExtraDmgHydro,
    ExtraDmgCryo,
    ExtraDmgAnemo,
    ExtraDmgGeo,
    ExtraDmgDendro,
    ExtraDmgPhysical,
    CriticalNormalAttack,
    CriticalChargedAttack,
    CriticalPlungingAttack,
    CriticalElementalSkill,
    CriticalDamageNormalAttack,
    CriticalDamageChargedAttack,
    CriticalDamagePlungingAttack,
    CriticalDamageElementalSkill,
    CriticalDamageElementalBurst,
    ExtraDmgNormalAttack,
    ExtraDmgChargedAttack,
    ExtraDmgPlungingAttack,
    ExtraDmgElementalSkill,
    ExtraDmgElementalBurst,
    HPRatioNormalAttack,
    DEFRatioElementalSkill,
    DEFRatioNormalAttack,
    DEFRatioChargedAttack,
    ATKRatioNormalAttack,
    ATKRatioChargedAttack,
    ATKRatioPlungingAttack,
    ATKRatioElementalSkill,
    ATKRatioElementalBurst,
    CriticalAttacking,
    SpeedNormalAttack,
    CriticalCryo,
    EnhanceSwirl,
    EnhanceSwirlElectro,
    EnhanceSwirlCryo,
    EnhanceSwirlPyro,
    EnhanceSwirlHydro,
    EnhanceShatter,
    SwirlExtraDmg,
    SwirlExpectedBonus,
    NahidaReactionCritRate,
    BloomFamilyCritRate,
    BloomFamilyCritDamage,
    BloomFamilyFlat,
    StellarConductEnabled,
    StellarSwirlEnabled,
    LunarElectroEnabled,
    LunarBloomEnabled,
    LunarCrystallizeEnabled,
    EnhanceBloom,
    EnhanceHyperbloom,
    EnhanceBurgeon,
    CriticalElectro,
    CriticalPyro,
    CriticalHydro,
    CriticalAnemo,
    CriticalDendro,
    CriticalGeo,
    CriticalPhysical,
    CriticalDamageCryo,
    CriticalDamageElectro,
    CriticalDamagePyro,
    CriticalDamageHydro,
    CriticalDamageAnemo,
    CriticalDamageDendro,
    CriticalDamageGeo,
    CriticalDamagePhysical,
    EnhanceOverload,
    EnhanceBurning,
    EnhanceSuperconduct,
    EnhanceElectroCharged,
    EnhanceAggravate,
    EnhanceSpread,
    EnhanceMoonelectro,
    EnhanceMoonelectroBase,
    EnhanceMoonCrystallizeBase,
    ElevateMoonelectro,
    ElevateMoonCrystallize,
    ExtraDmgDirectMoonCrystallize,
    ExtraDmgMoonCrystallize,
    CriticalMoonelectro,
    CriticalDamageMoonelectro,
    EnhanceMoonCrystallize,
    EnhanceMoonReaction,
    EnhanceMoonbloom,
    EnhanceMoonbloomBase,
    ElevateMoonbloom,
    MoonReactionDamageMultiplier,
    CriticalMoonReaction,
    CriticalDamageMoonReaction,
    CriticalMoonbloom,
    CriticalDamageMoonbloom,
    ExtraDmgMoonbloom,
    StellarSwirlBonus,
    StellarSwirlFlat,
    StellarSwirlCritRate,
    StellarSwirlCritDamage,
    StellarSwirlCritDamageHydroCryo,
    StellarSwirlElevation,
    StellarSwirlBaseBonus,
    StellarSwirlIndependentBaseMultiplier,
    VesnaDiscipline,
    StellarConductBaseMultiplier,
    StellarConductBaseBonus,
    EnhanceStellarSuperconduct,
    StellarConductFlat,
    StellarConductFlatElectro,
    StellarConductFlatCryo,
    StellarConductCritRate,
    StellarConductCritDamage,
    StellarConductCritDamageElectro,
    StellarConductCritDamageCryo,
    StellarConductElevation,
    NicoleGrant,
    EnhanceMelt,
    EnhanceVaporize,
}

use Stat::*;
pub fn elements(e: Element) -> (Stat, Stat) {
    use Element::*;
    match e {
        Pyro => (PyroBonus, ResMinusPyro),
        Cryo => (CryoBonus, ResMinusCryo),
        Hydro => (HydroBonus, ResMinusHydro),
        Electro => (ElectroBonus, ResMinusElectro),
        Geo => (GeoBonus, ResMinusGeo),
        Anemo => (AnemoBonus, ResMinusAnemo),
        Dendro => (DendroBonus, ResMinusDendro),
        Physical => (PhysicalBonus, ResMinusPhysical),
    }
}

pub fn affix(name: &str) -> Result<Stat> {
    Ok(match name {
        "HPFixed" => HPFixed,
        "HPPercentage" => HPPercentage,
        "ATKFixed" => ATKFixed,
        "ATKPercentage" => ATKPercentage,
        "DEFFixed" => DEFFixed,
        "DEFPercentage" => DEFPercentage,
        "ElementalMastery" => ElementalMastery,
        "CriticalRate" => CriticalRate,
        "CriticalDamage" => CriticalDamage,
        "Recharge" => Recharge,
        "HealingBonus" => HealingBonus,
        "PyroBonus" => PyroBonus,
        "CryoBonus" => CryoBonus,
        "HydroBonus" => HydroBonus,
        "ElectroBonus" => ElectroBonus,
        "GeoBonus" => GeoBonus,
        "AnemoBonus" => AnemoBonus,
        "DendroBonus" => DendroBonus,
        "PhysicalBonus" => PhysicalBonus,
        _ => return Err(Failure::unsupported("stat", name)),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct Contribution {
    pub source: String,
    pub stat: Stat,
    pub amount: f64,
}

#[derive(Clone)]
pub struct Panel {
    // Only add() writes above PhysicalBonus. Track non-finite values there
    // as they are written instead of rescanning all effect slots in finish().
    invalid_effect: bool,
    effect_changed: bool,
    values: [f64; EnhanceVaporize as usize + 1],
    moon: [f64; 3],
    pub(crate) sets: crate::equipment::Equipped,
    pub sources: Option<Vec<Contribution>>,
}

impl Index<Stat> for Panel {
    type Output = f64;
    fn index(&self, key: Stat) -> &Self::Output {
        &self.values[key as usize]
    }
}

/// A prefix is added in canonical slot order. Keeping the unfinished sums
/// avoids regrouping any f64 additions when the last piece changes.
#[derive(Clone, Default)]
pub(crate) struct RollTotals([f64; PhysicalBonus as usize + 1]);

impl RollTotals {
    pub(crate) fn add(&mut self, piece: &Piece) {
        for &(stat, value) in &piece.rolls {
            self.0[stat as usize] += value;
        }
    }
}

impl Panel {
    // Static character, weapon and external buff contributions precede
    // artifact rolls. Extreme inputs must reach finish() on a real build.
    pub(crate) fn within_magnitude(&self, limit: f64) -> bool {
        self.values.iter().chain(&self.moon).all(|x| x.abs() <= limit)
    }

    /// A conversion that reads total ATK minus a secondary grant uses
    /// opposite ends of that grant. It must leave the grant itself intact.
    pub(crate) fn swap_secondary_attack(&mut self, other: &mut Self) {
        let key = ATKFromSecondaryConversion as usize;
        std::mem::swap(&mut self.values[key], &mut other.values[key]);
    }

    pub(crate) fn has_four_piece(&self, name: &str) -> bool {
        !name.is_empty() && self.sets.full() == name
    }

    pub(crate) fn crit_stats(element: Element) -> (Stat, Stat) {
        match element {
            Element::Cryo => (CriticalCryo, CriticalDamageCryo),
            Element::Electro => (CriticalElectro, CriticalDamageElectro),
            Element::Pyro => (CriticalPyro, CriticalDamagePyro),
            Element::Hydro => (CriticalHydro, CriticalDamageHydro),
            Element::Anemo => (CriticalAnemo, CriticalDamageAnemo),
            Element::Dendro => (CriticalDendro, CriticalDamageDendro),
            Element::Geo => (CriticalGeo, CriticalDamageGeo),
            Element::Physical => (CriticalPhysical, CriticalDamagePhysical),
        }
    }

    /// The caller combines skill or reaction crit before clamping the rate.
    pub fn attack_crit(&self, element: Element) -> (f64, f64) {
        let (cr, cd) = Self::crit_stats(element);
        (
            self[CriticalRate] + self[CriticalAttacking] + self[cr],
            self[CriticalDamage] + self[cd],
        )
    }

    pub fn new(trace: bool) -> Self {
        let mut p = Self {
            invalid_effect:false,
            effect_changed: true,
            values: [0.; EnhanceVaporize as usize + 1],
            moon: [0.; 3],
            sets: Default::default(),
            sources: trace.then(Vec::new),
        };
        p.add("base", CriticalRate, 0.05);
        p.add("base", CriticalDamage, 0.5);
        p.add("base", Recharge, 1.);
        p
    }

    pub(crate) fn next_build(&mut self, base: &Panel) {
        // SearchPanel always uses one immutable base. Traces own a source
        // list, so a traced panel always needs the full reset.
        if self.effect_changed || self.sources.is_some() {
            self.clone_from(base);
            self.effect_changed = false;
        } else {
            // add_rolls overwrites the prefix with base + totals.
            self.sets = base.sets;
            self.moon = base.moon;
        }
    }

    pub fn add(&mut self, source: &str, stat: Stat, amount: f64) {
        let value = &mut self.values[stat as usize];
        *value += amount;
        if stat as usize > PhysicalBonus as usize {
            self.invalid_effect |= !value.is_finite();
            self.effect_changed = true;
        }
        self.record(source, stat, amount);
    }

    fn record(&mut self, source: &str, stat: Stat, amount: f64) {
        if let Some(log) = self.sources.as_mut() {
            if amount != 0. {
                log.push(Contribution {
                    source: source.to_owned(),
                    stat,
                    amount,
                })
            }
        }
    }

    /// The published panel groups artifact affixes by stat. Accumulate that
    /// contribution before adding it to the character, but keep each source
    /// for detail views. All keys accepted by affix() end at PhysicalBonus.
    pub(crate) fn add_rolls(&mut self, base: &Panel, gear: &[&Piece], prefix: Option<&RollTotals>) {
        let mut totals = prefix.cloned().unwrap_or_default();
        let remaining = if prefix.is_some() {
            &gear[gear.len() - 1..]
        } else {
            gear
        };
        for piece in remaining {
            totals.add(piece);
        }
        if self.sources.is_some() {
            for piece in gear {
                let source = format!("artifact/{}", piece.id);
                for &(key, value) in &piece.rolls {
                    self.record(&source, key, value);
                }
            }
        }
        for ((stat, &initial), amount) in self.values.iter_mut().zip(&base.values).zip(totals.0) {
            *stat = initial + amount;
        }
    }

    /// The two Gleaming Moon sets share a team cap. Old saved buffs may
    /// already declare both types. A second source cannot add the same type.
    pub fn moon_claim(&mut self, name: &str, claim: f64, mastery: f64) {
        let total = |m: [f64; 3]| {
            if m[0] > 0. && m[1] > 0. {
                0.2
            } else {
                m[0].max(m[1])
            }
        };
        let previous = total(self.moon);
        let index = usize::from(name == "SpinMoonSerenade");
        self.moon[index] = self.moon[index].max(claim);
        self.add(name, EnhanceMoonReaction, total(self.moon) - previous);
        if mastery > self.moon[2] {
            self.add(name, ElementalMastery, mastery - self.moon[2]);
            self.moon[2] = mastery;
        }
    }

    pub fn finish(&mut self) -> Result<()> {
        for (key, base, ratio, fixed) in [
            (HP, HPBase, HPPercentage, HPFixed),
            (ATK, ATKBase, ATKPercentage, ATKFixed),
            (DEF, DEFBase, DEFPercentage, DEFFixed),
        ] {
            self.values[key as usize] = self[base] * (1. + self[ratio]) + self[fixed];
        }
        self.values[ATK as usize] += self[ATKFromSecondaryConversion];
        self.values[ReactionMastery as usize] =
            self[ElementalMastery] + self[ElementalMasteryExtra];
        // On error preserve the first invalid index across the whole panel.
        let checked = if self.invalid_effect { &self.values[..] } else { &self.values[..=PhysicalBonus as usize] };
        if let Some(i) = checked.iter().position(|x| !x.is_finite()) {
            return Err(Failure::new(
                "panel",
                format!("stats[{i}]"),
                "non-finite attribute",
            ));
        }
        Ok(())
    }

    pub fn describe(&self, owner: &str) -> Value {
        let mut panel = self.describe_stats(owner);
        if let Some(sources) = &self.sources {
            panel["sources"] = json!(sources);
        }
        panel
    }

    pub(crate) fn describe_stats(&self, owner: &str) -> Value {
        json!({"recipient":owner, "sources":null, "atk":self[ATK],"hp":self[HP],"def":self[DEF],
            "base_atk":self[ATKBase],"base_hp":self[HPBase],"base_def":self[DEFBase],
            "critical":self[CriticalRate],"critical_damage":self[CriticalDamage],"recharge":self[Recharge],
            "elemental_mastery":self[ReactionMastery],"elemental_mastery_convertible":self[ElementalMastery],
            "elemental_mastery_extra":self[ElementalMasteryExtra],"healing_bonus":self[HealingBonus],
            "shield_strength":self[ShieldStrength],"bonus_cryo":self[CryoBonus],"bonus_pyro":self[PyroBonus],
            "bonus_hydro":self[HydroBonus],"bonus_anemo":self[AnemoBonus],"bonus_geo":self[GeoBonus],
            "bonus_electro":self[ElectroBonus],"bonus_dendro":self[DendroBonus],"bonus_physical":self[PhysicalBonus]})
    }
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub id: u64,
    pub slot: Slot,
    pub set: crate::equipment::SetName,
    pub rolls: Vec<(Stat, f64)>,
}

impl Piece {
    pub fn new(item: &Artifact) -> Result<Self> {
        let rolls = std::iter::once(&item.main_stat)
            .chain(item.sub_stats.iter())
            .map(|(k, v)| Ok((affix(k)?, finite("input", k, *v)?)))
            .collect::<Result<_>>()?;
        Ok(Self {
            id: item.id,
            slot: item.slot,
            set: item.set_name.as_str().into(),
            rolls,
        })
    }
}

pub fn pieces(items: &[Artifact]) -> Result<Vec<Piece>> {
    let mut ids = std::collections::HashSet::new();
    let mut gear = items
        .iter()
        .enumerate()
        .map(|(i, a)| {
            if !ids.insert(a.id) {
                return Err(Failure::new(
                    "input",
                    format!("artifacts[{i}].id"),
                    format!("duplicate id {}", a.id),
                ));
            }
            Piece::new(a).map_err(|e| e.at(format!("artifacts[{i}]")))
        })
        .collect::<Result<Vec<_>>>()?;
    // Damage, DSL, panel and gain take arbitrary-order equipped lists.
    // Use the optimizer's canonical slot order for the same floating sums.
    gear.sort_by_key(|piece| piece.slot);
    Ok(gear)
}
