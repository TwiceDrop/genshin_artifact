//! Single-character set effects. Time and event simulation live in the timeline.
use super::fields::SETS;
use crate::{
    panel::{elements, Panel, Piece, Stat::*},
    timeline::Element,
    Failure, Result,
};
use serde_json::Value;

// The only set contribution to recharge. With five slots it can occur
// twice, in the same order as the two active pairs.
pub(super) const RECHARGE_PAIR: f64 = 0.2;

/// Resolve an artifact's set once, when its rolls are decoded. Unknown names
/// keep their original spelling so only an equipped item raises the error.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SetName {
    Known(u8),
    Empty,
    Unknown(Box<str>),
}

impl From<&str> for SetName {
    fn from(name: &str) -> Self {
        if name == "Empty" {
            return Self::Empty;
        }
        match SETS.binary_search_by_key(&name, |row| row.0) {
            Ok(index) => Self::Known(index as u8),
            Err(_) => Self::Unknown(name.into()),
        }
    }
}

impl std::ops::Deref for SetName {
    type Target = str;
    fn deref(&self) -> &str {
        match self {
            Self::Known(index) => SETS[*index as usize].0,
            Self::Empty => "Empty",
            Self::Unknown(name) => name,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Field {
    Number(f64),
    Flag(bool),
    One(Element),
    Many,
}
type Fields = [(&'static str, Field)];
pub(super) type SetSpec = (&'static str, &'static str, &'static Fields);

/// Five slots can activate two distinct two-piece effects or one four-piece
/// effect. Store one-based table indices so every snapshot keeps the exact
/// build it belongs to, without a map or strings per candidate.
#[derive(Default, Clone, Copy)]
pub(crate) struct Equipped {
    pair: [u8; 2],
    full: u8,
}

impl Equipped {
    fn insert(&mut self, index: usize, count: usize) {
        const {
            assert!(SETS.len() <= u8::MAX as usize);
        }
        let code = (index + 1) as u8;
        self.pair[usize::from(self.pair[0] != 0)] = code;
        if count >= 4 {
            self.full = code;
        }
    }
    pub(super) fn pair(self, set: &str) -> bool {
        self.pair
            .iter()
            .any(|&i| i != 0 && SETS[i as usize - 1].0 == set)
    }
    pub(crate) fn full(self) -> &'static str {
        if self.full == 0 {
            ""
        } else {
            SETS[self.full as usize - 1].0
        }
    }
}

/// Only the final artifact varies. Its set crosses a threshold exactly
/// when the prefix contains one or three pieces of that set.
pub(super) struct SetPrefix {
    unchanged: Equipped,
    with_last: [Equipped; SETS.len()],
}

impl SetPrefix {
    pub(super) fn for_pieces(pieces: &[&Piece]) -> Option<Self> {
        let mut counts = [0u8; SETS.len()];
        let mut order = [0; 4];
        let mut length = 0;
        for piece in pieces {
            match piece.set {
                SetName::Empty => (),
                SetName::Unknown(_) => return None,
                SetName::Known(id) => {
                    let count = &mut counts[id as usize];
                    if *count == 0 {
                        order[length] = id;
                        length += 1;
                    }
                    *count += 1;
                }
            }
        }
        let order = &order[..length];
        let active = |last: Option<u8>| {
            let mut out = Equipped::default();
            for &id in order {
                let count = counts[id as usize] as usize + usize::from(last == Some(id));
                if count >= 2 {
                    out.insert(id as usize, count);
                }
            }
            out
        };
        let unchanged = active(None);
        let mut with_last = [unchanged; SETS.len()];
        for &id in order {
            if counts[id as usize] % 2 != 0 {
                with_last[id as usize] = active(Some(id));
            }
        }
        Some(Self { unchanged, with_last })
    }

    fn equipped(&self, last: &Piece) -> Option<Equipped> {
        match last.set {
            SetName::Known(id) => Some(self.with_last[id as usize]),
            SetName::Empty => Some(self.unchanged),
            SetName::Unknown(_) => None,
        }
    }
}

/// The public entry point populates the metadata defaults only for an explicit
/// object (including {}). A missing config has separate combat defaults.
pub(super) struct Sets {
    pub(super) team: bool,
    pub(super) shared: crate::buffs::SharedSets,
    pub(super) moon_override: Option<f64>,
    explicit: bool,
    melee: bool,
    element: Element,
    overrides: Vec<(usize, &'static str, Field)>,
    scroll: Vec<Element>,
}

impl Sets {
    // Set configuration can supply both factors and divisors (weighted
    // effects). Exclude subnormal weights before constructing intervals.
    pub(super) fn within_magnitude(&self, limit: f64) -> bool {
        self.overrides.iter().all(|(_, _, field)| match field {
            Field::Number(x) => *x == 0. || (limit.recip()..=limit).contains(&x.abs()),
            _ => true,
        })
    }

    pub(super) fn prepare(value: Option<&Value>, melee: bool, element: Element) -> Result<Self> {
        let mut out = Self {
            team: false,
            shared: Default::default(),
            moon_override: None,
            explicit: value.is_some(),
            melee,
            element,
            overrides: vec![],
            scroll: vec![],
        };
        let Some(value) = value else { return Ok(out) };
        let configs = value
            .as_object()
            .ok_or_else(|| Failure::new("input", "artifact_config", "expected an object"))?;
        for (key, entry) in configs {
            if entry.is_null() {
                continue;
            }
            let path = format!("artifact_config.{key}");
            let index = SETS
                .iter()
                .position(|(_, k, _)| *k == key)
                .ok_or_else(|| Failure::unsupported(&path, key))?;
            let values = entry
                .as_object()
                .ok_or_else(|| Failure::new("input", &path, "expected an object"))?;
            for (name, v) in values {
                let err = || Failure::unsupported(format!("{path}.{name}"), v);
                let &(label, kind) = SETS[index]
                    .2
                    .iter()
                    .find(|(k, _)| *k == name)
                    .ok_or_else(err)?;
                let parsed = match kind {
                    Field::Number(_) => Field::Number(v.as_f64().ok_or_else(err)?),
                    Field::Flag(_) => Field::Flag(v.as_bool().ok_or_else(err)?),
                    Field::One(_) => {
                        Field::One(serde_json::from_value(v.clone()).map_err(|_| err())?)
                    }
                    Field::Many => {
                        out.scroll = serde_json::from_value(v.clone()).map_err(|_| err())?;
                        out.scroll.sort_unstable();
                        out.scroll.dedup();
                        Field::Many
                    }
                };
                out.overrides.push((index, label, parsed));
            }
        }
        Ok(out)
    }

    /// Returns true for a completed Emblem, whose bonus depends on final ER.
    pub(super) fn apply(&self, p: &mut Panel, pieces: &[&Piece]) -> Result<bool> {
        let mut counts = [0u8; SETS.len()];
        for piece in pieces {
            if let SetName::Known(id) = piece.set {
                let count = &mut counts[id as usize];
                *count = count.saturating_add(1);
            }
        }
        // Apply each set at its first slot, preserving the order of floating
        // additions, trace entries and errors even with interleaved pairs.
        let mut emblem = false;
        for piece in pieces {
            let index = match &piece.set {
                SetName::Empty => continue,
                SetName::Known(index) => *index as usize,
                SetName::Unknown(name) => {
                    return Err(Failure::unsupported(
                        format!("artifact[{}].set_name", piece.id),
                        name,
                    ))
                }
            };
            let count = std::mem::take(&mut counts[index]);
            if count >= 2 {
                emblem |= self.apply_set(p, index, count as usize)?;
            }
        }
        Ok(emblem)
    }

    pub(super) fn apply_last(&self, p: &mut Panel, pieces: &[&Piece], prefix: Option<&SetPrefix>) -> Result<bool> {
        let Some(active) = prefix.and_then(|s| s.equipped(pieces.last()?)) else {
            return self.apply(p, pieces);
        };
        let mut emblem = false;
        for code in active.pair {
            if code == 0 {
                break;
            }
            // Set effects depend only on crossing the two- and four-piece thresholds.
            let count = if code == active.full { 4 } else { 2 };
            emblem |= self.apply_set(p, code as usize - 1, count)?;
        }
        Ok(emblem)
    }

    fn apply_set(&self, p: &mut Panel, index: usize, count: usize) -> Result<bool> {
        p.sets.insert(index, count);
        let (name, _, fields) = SETS[index];
        let field = |key: &str| {
            // Automatic action rules replace manual coverage, even when the
            // four pieces were selected only by the current search candidate.
            if self.team && super::axis::automatic(name) {
                let kind = fields.iter().find(|(k, _)| *k == key).unwrap().1;
                return match kind {
                    Field::Number(_) => Field::Number(0.),
                    Field::Flag(_) => Field::Flag(false),
                    _ => kind,
                };
            }
            if let Some((_, _, v)) = self
                .overrides
                .iter()
                .find(|(i, k, _)| *i == index && *k == key)
            {
                return *v;
            }
            let default = fields
                .iter()
                .find(|(k, _)| *k == key)
                .expect("declared artifact field")
                .1;
            match default {
                Field::Number(_) if !self.explicit => {
                    Field::Number(if name == "EchoesOfAnOffering" {
                        0.5053
                    } else {
                        0.
                    })
                }
                _ => default,
            }
        };
        let n = |key| match field(key) {
            Field::Number(x) => x,
            _ => unreachable!(),
        };
        let rate = || n("rate");
        let flag = |key| match field(key) {
            Field::Flag(x) => x,
            _ => unreachable!(),
        };
        let chosen = || match field("element") {
            Field::One(e) => elements(e),
            _ => unreachable!(),
        };
        let mut add = |stat, x| p.add(name, stat, x);
        // Only outgoing combat and wearer panel stats enter a single hit.
        match name {
            "Adventurer" => add(HPFixed, 1000.),
            "ArchaicPetra" => add(GeoBonus, 0.15),
            "Berserker" => add(CriticalRate, 0.12),
            "BlizzardStrayer" | "FinaleOfTheDeepGalleries" => add(CryoBonus, 0.15),
            "BloodstainedChivalry" | "PaleFlame" => add(PhysicalBonus, 0.25),
            "CrimsonWitchOfFlames" => add(PyroBonus, 0.15),
            "DeepwoodMemories" => add(DendroBonus, 0.15),
            "DefendersWill" | "HuskOfOpulentDreams" => add(DEFPercentage, 0.30),
            "DesertPavilionChronicle" | "ViridescentVenerer" => add(AnemoBonus, 0.15),
            "EmblemOfSeveredFate"
            | "Scholar"
            | "TheExile"
            | "SpinMoonSerenade"
            | "HeavensGift"
            | "EmpyreanSojourn" => add(Recharge, RECHARGE_PAIR),
            "FlowerOfParadiseLost"
            | "GildedDreams"
            | "Instructor"
            | "RealmMirrorNight"
            | "WanderersTroupe"
            | "AubadeOfMorningstarAndMoon" => add(ElementalMastery, 80.),
            "Gambler" | "GoldenTroupe" => add(BonusElementalSkill, 0.2),
            "HeartOfDepth" | "NymphsDream" => add(HydroBonus, 0.15),
            "LongNightsOath" => add(BonusPlungingAttack, 0.25),
            "LuckyDog" => add(DEFFixed, 100.),
            "MaidenBeloved" | "OceanHuedClam" | "SongOfDaysPast" => add(HealingBonus, 0.15),
            "MarechausseeHunter" | "MartialArtist" => {
                add(BonusNormalAttack, 0.15);
                add(BonusChargedAttack, 0.15);
            }
            "NoblesseOblige" => add(BonusElementalBurst, 0.2),
            "ObsidianCodex" => add(BonusBase, 0.15 * n("set2_rate")),
            "RetracingBolide" => add(ShieldStrength, 0.35),
            "TenacityOfTheMillelith" | "VourukashasGlow" => add(HPPercentage, 0.2),
            "ThunderingFury" => add(ElectroBonus, 0.15),
            "BraveHeart"
            | "EchoesOfAnOffering"
            | "GladiatorsFinale"
            | "ResolutionOfSojourner"
            | "ShimenawasReminiscence"
            | "VermillionHereafter"
            | "NighttimeWhispersInTheEchoingWoods"
            | "FragmentOfHarmonicWhimsy"
            | "UnfinishedReverie"
            | "ADayCarvedFromRisingWinds"
            | "DisenchantmentInDeepShadow"
            | "ScarletProof"
            | "HeartOfTheFurnace"
            | "EpochalAdvent" => add(ATKPercentage, 0.18),
            "PrayersForDestiny"
            | "PrayersForIllumination"
            | "PrayersForWisdom"
            | "PrayersToSpringtime"
            | "Lavawalker"
            | "Thundersoother"
            | "TinyMiracle"
            | "TravelingDoctor"
            | "ScrollOfTheHeroOfCinderCity" => (),
            _ => return Err(Failure::unsupported("artifact.effect2", name)),
        }
        if count < 4 {
            return Ok(false);
        }
        // Compare only four-piece effects. Pair bonuses belong to the wearer.
        let mut add = |stat, x| p.add(name, stat, self.shared.additional(name, stat, x));
        match name {
            "ArchaicPetra" => add(chosen().0, 0.35 * rate()),
            "Berserker" => add(CriticalRate, 0.24 * rate()),
            // A team reads the target's pre-hit Cryo and Frozen status.
            // The two-piece Cryo bonus above always remains active.
            "BlizzardStrayer" if self.team => (),
            "BlizzardStrayer" => add(CriticalAttacking, n("critical_bonus")),
            "BloodstainedChivalry" => add(BonusChargedAttack, 0.5 * rate()),
            "BraveHeart" => add(BonusBase, 0.3 * rate()),
            "CrimsonWitchOfFlames" => {
                add(PyroBonus, 0.075 * n("level"));
                for k in [EnhanceVaporize, EnhanceMelt] {
                    add(k, 0.15)
                }
                for k in [EnhanceOverload, EnhanceBurning, EnhanceBurgeon] {
                    add(k, 0.4)
                }
            }
            "DeepwoodMemories" => add(ResMinusDendro, 0.3 * rate()),
            "EchoesOfAnOffering" => add(ATKRatioNormalAttack, 0.7 * rate()),
            "EmblemOfSeveredFate" => return Ok(true),
            "FlowerOfParadiseLost" => {
                let gain = 0.4 + 0.1 * n("stack");
                for k in [EnhanceBloom, EnhanceBurgeon, EnhanceHyperbloom] {
                    add(k, gain)
                }
                add(EnhanceMoonbloom, gain * 0.25);
            }
            "DesertPavilionChronicle" | "ShimenawasReminiscence" => {
                let gain = if name == "DesertPavilionChronicle" {
                    0.40
                } else {
                    0.50
                };
                for k in [BonusNormalAttack, BonusChargedAttack, BonusPlungingAttack] {
                    add(k, gain * rate())
                }
            }
            "GildedDreams" => {
                add(ATKPercentage, 0.14 * n("same_count") * rate());
                add(ElementalMastery, 50. * n("diff_count") * rate());
            }
            "GladiatorsFinale" => {
                if self.melee {
                    add(BonusNormalAttack, 0.35)
                }
            }
            "GoldenTroupe" => add(BonusElementalSkill, 0.25 * (1. + rate())),
            "HeartOfDepth" | "MartialArtist" | "RetracingBolide" => {
                let gain = match name {
                    "HeartOfDepth" => 0.30,
                    "MartialArtist" => 0.25,
                    _ => 0.40,
                };
                add(BonusNormalAttack, gain * rate());
                add(BonusChargedAttack, gain * rate());
            }
            "HuskOfOpulentDreams" => {
                add(DEFPercentage, 0.06 * n("level"));
                add(GeoBonus, 0.06 * n("level"));
            }
            "Instructor" => add(ElementalMastery, 120. * rate()),
            "Lavawalker" | "Thundersoother" => add(BonusBase, 0.35 * rate()),
            "MarechausseeHunter" => add(CriticalRate, 0.12 * n("stack")),
            "NoblesseOblige" => add(ATKPercentage, 0.20 * rate()),
            "NymphsDream" => {
                let (a, b, c) = (n("w1"), n("w2"), n("w3"));
                let total = a + b + c;
                if total != 0. {
                    add(
                        ATKPercentage,
                        (0.07 * a + 0.16 * b + 0.25 * c) * rate() / total,
                    );
                    add(
                        HydroBonus,
                        (0.04 * a + 0.09 * b + 0.15 * c) * rate() / total,
                    );
                }
            }
            "PaleFlame" => {
                add(ATKPercentage, 0.09 * n("avg_level"));
                add(PhysicalBonus, 0.25 * n("full_rate"));
            }
            "ResolutionOfSojourner" => add(CriticalChargedAttack, 0.3),
            "RealmMirrorNight" | "SpinMoonSerenade" => {
                let state = self.moon_override.unwrap_or_else(|| n("moon_state"));
                if name == "RealmMirrorNight" {
                    add(CriticalRate, 0.15 * state)
                }
                // Old presets may declare both distinct moonlight effects.
                let count = if self.moon_override == Some(0.) {
                    0.
                } else if n("moon_reaction_bonus") == 2. {
                    2.
                } else if state > 0. {
                    1.
                } else {
                    0.
                };
                p.moon_claim(
                    name,
                    0.1 * count,
                    if name == "SpinMoonSerenade" {
                        60. * state
                    } else {
                        0.
                    },
                );
            }
            "TenacityOfTheMillelith" => {
                add(ATKPercentage, 0.20 * rate());
                add(ShieldStrength, 0.30 * rate());
            }
            "ThunderingFury" => {
                for k in [
                    EnhanceOverload,
                    EnhanceElectroCharged,
                    EnhanceSuperconduct,
                    EnhanceHyperbloom,
                ] {
                    add(k, 0.4)
                }
                add(EnhanceAggravate, 0.2);
                add(EnhanceMoonelectro, 0.2);
            }
            "VermillionHereafter" => add(ATKPercentage, n("rate_q") * (0.08 + 0.1 * n("stack"))),
            "ViridescentVenerer" => {
                add(EnhanceSwirl, 0.6);
                // Both bonuses belong to the wearer. The team's timed
                // resistance reduction is handled separately on the target.
                add(StellarSwirlBonus, 0.2);
                add(chosen().1, 0.4 * rate());
            }
            "VourukashasGlow" => {
                for k in [BonusElementalSkill, BonusElementalBurst] {
                    add(k, 0.10 + 0.08 * n("stack"))
                }
            }
            "WanderersTroupe" => {
                if !self.melee {
                    add(BonusChargedAttack, 0.35)
                }
            }
            "SongOfDaysPast" => add(ExtraDmgBase, 0.08 * n("regeneration").min(15000.) * rate()),
            "NighttimeWhispersInTheEchoingWoods" => {
                add(GeoBonus, n("rate1") * (0.20 + 0.30 * n("rate2")))
            }
            "FragmentOfHarmonicWhimsy" => add(BonusBase, 0.18 * n("level")),
            "UnfinishedReverie" => add(BonusBase, 0.5 * rate()),
            "ScrollOfTheHeroOfCinderCity" => {
                for &e in &self.scroll {
                    add(elements(e).0, 0.12 * n("rate1") + 0.28 * n("rate2"))
                }
            }
            "ObsidianCodex" => add(CriticalRate, 0.4 * n("set4_rate")),
            "LongNightsOath" => add(BonusPlungingAttack, 0.15 * n("level")),
            "FinaleOfTheDeepGalleries" => {
                add(BonusNormalAttack, 0.6 * n("rate1"));
                add(BonusElementalBurst, 0.6 * n("rate2"));
            }
            "AubadeOfMorningstarAndMoon" => add(
                EnhanceMoonReaction,
                rate() * if flag("is_ascendant_gleam") { 0.6 } else { 0.2 },
            ),
            "ADayCarvedFromRisingWinds" => {
                add(ATKPercentage, 0.25 * rate());
                if flag("is_completed_witch_homework") {
                    add(CriticalRate, 0.2 * rate())
                }
            }
            "HeavensGift" => {
                if flag("is_completed_witch_homework") {
                    let active = flag("is_secret_arts");
                    // The single-character panel grants only the wearer's
                    // element. The on-field ally is handled by the team engine.
                    add(
                        elements(self.element).0,
                        rate() * if active { 0.4 } else { 0.2 },
                    );
                }
            }
            "DisenchantmentInDeepShadow" => {
                add(EnhanceSuperconduct, 0.8);
                add(EnhanceStellarSuperconduct, 0.4);
                add(CriticalRate, 0.16 * rate());
            }
            "ScarletProof" => {
                add(CriticalRate, 0.16 * rate());
                add(StellarSwirlBonus, 0.4 * rate());
            }
            "HeartOfTheFurnace" => {
                add(ATKPercentage, 0.12 * rate());
                add(StellarSwirlBonus, 0.5 * rate());
                add(EnhanceStellarSuperconduct, 0.5 * rate());
            }
            "EpochalAdvent" => {
                add(CriticalCryo, 0.2 * rate());
                if self.element == Element::Cryo {
                    add(StellarSwirlCritRate, 0.2 * rate());
                    add(StellarConductCritRate, 0.2 * rate());
                }
            }
            "EmpyreanSojourn" => {
                add(BonusElementalSkill, 0.25);
                add(BonusElementalBurst, 0.25);
            }
            // No outgoing modifiers on this path. A triggered event (energy,
            // cooldown reset, incoming heal, bubble, etc.) is outside a hit.
            "Adventurer"
            | "DefendersWill"
            | "Gambler"
            | "LuckyDog"
            | "MaidenBeloved"
            | "OceanHuedClam"
            | "PrayersForDestiny"
            | "PrayersForIllumination"
            | "PrayersForWisdom"
            | "PrayersToSpringtime"
            | "Scholar"
            | "TheExile"
            | "TinyMiracle"
            | "TravelingDoctor" => (),
            _ => return Err(Failure::unsupported("artifact.effect4", name)),
        }
        Ok(false)
    }
}
