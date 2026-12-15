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

impl Panel {
    pub(crate) fn has_four_piece(&self, name: &str) -> bool {
        !name.is_empty() && self.sets.full() == name
    }

    /// The caller combines skill or reaction crit before clamping the rate.
    pub fn attack_crit(&self, element: Element) -> (f64, f64) {
        let (cr, cd) = match element {
            Element::Cryo => (CriticalCryo, CriticalDamageCryo),
            Element::Electro => (CriticalElectro, CriticalDamageElectro),
            Element::Pyro => (CriticalPyro, CriticalDamagePyro),
            Element::Hydro => (CriticalHydro, CriticalDamageHydro),
            Element::Anemo => (CriticalAnemo, CriticalDamageAnemo),
            Element::Dendro => (CriticalDendro, CriticalDamageDendro),
            Element::Geo => (CriticalGeo, CriticalDamageGeo),
            Element::Physical => (CriticalPhysical, CriticalDamagePhysical),
        };
        (
            self[CriticalRate] + self[CriticalAttacking] + self[cr],
            self[CriticalDamage] + self[cd],
        )
    }

    pub fn new(trace: bool) -> Self {
        let mut p = Self {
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

    pub fn add(&mut self, source: &str, stat: Stat, amount: f64) {
        self.values[stat as usize] += amount;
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
    pub(crate) fn add_rolls(&mut self, gear: &[&Piece]) {
        let mut totals = [0.; PhysicalBonus as usize + 1];
        for piece in gear {
            let source = self
                .sources
                .as_ref()
                .map(|_| format!("artifact/{}", piece.id));
            for &(key, value) in &piece.rolls {
                totals[key as usize] += value;
                if let Some(source) = &source {
                    self.record(source, key, value);
                }
            }
        }
        for (stat, amount) in self.values.iter_mut().zip(totals) {
            *stat += amount;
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
        if let Some(i) = self.values.iter().position(|x| !x.is_finite()) {
            return Err(Failure::new(
                "panel",
                format!("stats[{i}]"),
                "non-finite attribute",
            ));
        }
        Ok(())
    }

    pub fn describe(&self, owner: &str) -> Value {
        json!({"recipient":owner, "sources":self.sources, "atk":self[ATK],"hp":self[HP],"def":self[DEF],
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
    pub set: String,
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
            set: item.set_name.clone(),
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
