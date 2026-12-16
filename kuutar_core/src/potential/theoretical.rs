//! A theoretical set represents a population of rolls, not the player's
//! inventory. The actual panel and value always come from the shared objective.
use super::{blocked, remaining, ROLLS};
use crate::{
    dsl::Scratch,
    error::finite,
    input::{Input, Slot},
    panel::{
        Piece,
        Stat::{self, *},
    },
    search::Objective,
    Failure, Result, SearchControl, SearchProgress,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::hash_map::RandomState,
    hash::BuildHasher,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

// Five-star sets present in the published kernel, in published pair order.
// The seasonal facade only supports already owned artifacts of its two sets.
const SETS: &[&str] = &[
    "ArchaicPetra",
    "BlizzardStrayer",
    "BloodstainedChivalry",
    "CrimsonWitchOfFlames",
    "DeepwoodMemories",
    "EchoesOfAnOffering",
    "EmblemOfSeveredFate",
    "FlowerOfParadiseLost",
    "DesertPavilionChronicle",
    "GildedDreams",
    "GladiatorsFinale",
    "GoldenTroupe",
    "HeartOfDepth",
    "HuskOfOpulentDreams",
    "Lavawalker",
    "MaidenBeloved",
    "MarechausseeHunter",
    "NoblesseOblige",
    "NymphsDream",
    "OceanHuedClam",
    "PaleFlame",
    "RealmMirrorNight",
    "RetracingBolide",
    "ShimenawasReminiscence",
    "SpinMoonSerenade",
    "TenacityOfTheMillelith",
    "ThunderingFury",
    "Thundersoother",
    "VermillionHereafter",
    "ViridescentVenerer",
    "VourukashasGlow",
    "WanderersTroupe",
    "SongOfDaysPast",
    "NighttimeWhispersInTheEchoingWoods",
    "FragmentOfHarmonicWhimsy",
    "UnfinishedReverie",
    "ScrollOfTheHeroOfCinderCity",
    "ObsidianCodex",
    "LongNightsOath",
    "FinaleOfTheDeepGalleries",
    "AubadeOfMorningstarAndMoon",
    "ADayCarvedFromRisingWinds",
    "HeavensGift",
    "DisenchantmentInDeepShadow",
    "ScarletProof",
    "HeartOfTheFurnace",
];
const MAINS: [&[Stat]; 3] = [
    &[
        ATKPercentage,
        DEFPercentage,
        HPPercentage,
        ElementalMastery,
        Recharge,
    ],
    &[
        ATKPercentage,
        DEFPercentage,
        HPPercentage,
        ElementalMastery,
        DendroBonus,
        PyroBonus,
        ElectroBonus,
        HydroBonus,
        CryoBonus,
        AnemoBonus,
        GeoBonus,
        PhysicalBonus,
    ],
    &[
        ATKPercentage,
        DEFPercentage,
        HPPercentage,
        ElementalMastery,
        CriticalRate,
        CriticalDamage,
        HealingBonus,
    ],
];
const SLOTS: [Slot; 5] = [
    Slot::Flower,
    Slot::Feather,
    Slot::Sand,
    Slot::Goblet,
    Slot::Head,
];
// The published rule counts 5,000 individual artifacts. All are accepted.
const BUILDS: usize = 5000 / SLOTS.len();
const RETAIN: usize = 100;

fn main_value(stat: Stat) -> f64 {
    match stat {
        HPFixed => 4780.,
        ATKFixed => 311.,
        Recharge => 0.518,
        CriticalRate => 0.311,
        HPPercentage | ATKPercentage | PyroBonus | ElectroBonus | HydroBonus | AnemoBonus
        | CryoBonus | GeoBonus | DendroBonus => 0.466,
        DEFPercentage | PhysicalBonus => 0.583,
        CriticalDamage => 0.622,
        HealingBonus => 0.359,
        ElementalMastery => 187.,
        _ => unreachable!("main stat from MAINS"),
    }
}

// SplitMix64 gives repeatable seeded experiments on both supported ABIs.
// The seed is chosen independently for every unseeded request.
struct Rolls(u64);
impl Rolls {
    fn draw(&mut self, n: u32) -> u32 {
        loop {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut x = self.0;
            x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            let value = (x ^ (x >> 31)) as u32;
            // Draw from a whole number of n-way buckets.
            if value >= n.wrapping_neg() % n {
                return value % n;
            }
        }
    }

    fn fill(&mut self, piece: &mut Piece) {
        piece.rolls.truncate(1);
        let mut mask = blocked(piece.rolls[0].0);
        let mut names = [0; 4];
        // One third start with four lines. Others use the first upgrade
        // to reveal their fourth, leaving four upgrades instead of five.
        let upgrades = if self.draw(3) == 0 { 5 } else { 4 };
        for name in &mut names {
            let mut pick = self.draw(remaining(mask).map(|(_, n)| n).sum());
            for (i, n) in remaining(mask) {
                if pick < n {
                    *name = i;
                    break;
                }
                pick -= n;
            }
            mask |= 1 << *name;
            let roll = &ROLLS[*name];
            piece
                .rolls
                .push((roll.stat, roll.high[self.draw(4) as usize]));
        }
        for _ in 0..upgrades {
            let row = self.draw(4) as usize;
            piece.rolls[row + 1].1 += ROLLS[names[row]].high[self.draw(4) as usize];
        }
    }
}

#[derive(Clone, Copy, Serialize)]
enum Combination {
    Set4(&'static str),
    Set22([&'static str; 2]),
}
#[derive(Serialize)]
struct Row {
    set_type: Combination,
    stats: [Stat; 3],
    value: f64,
}

fn gear(first: &str, second: &str, stats: [Stat; 3]) -> [Piece; 5] {
    let main = [HPFixed, ATKFixed, stats[0], stats[1], stats[2]];
    let sets = [first, first, second, second, "Empty"];
    std::array::from_fn(|i| Piece {
        id: i as u64 + 1,
        slot: SLOTS[i],
        set: sets[i].into(),
        rolls: vec![(main[i], main_value(main[i]))],
    })
}

struct Experiment {
    objective: Objective,
    scratch: Scratch,
    rolls: Rolls,
}
impl Experiment {
    fn domains(&mut self) -> Result<(Vec<Combination>, [Vec<Stat>; 3])> {
        let score =
            |items: &[&Piece], scratch: &mut Scratch| self.objective.exact(items, None, scratch);
        let base = score(&[], &mut self.scratch)?;
        let better = |v: f64| {
            if self.objective.ascending() {
                v < base
            } else {
                v > base
            }
        };
        let mut mains: [Vec<Stat>; 3] = Default::default();
        for (list, eligible) in mains.iter_mut().zip(MAINS) {
            for &key in eligible {
                let test = Piece {
                    id: 1,
                    slot: Slot::Flower,
                    set: "Empty".into(),
                    rolls: vec![(key, 10000.)],
                };
                if better(score(&[&test], &mut self.scratch)?) {
                    list.push(key);
                }
            }
        }
        let mut sets = Vec::new();
        let mut pair = Vec::new();
        for &name in SETS {
            let mut test = gear(name, name, [ATKPercentage; 3]);
            for item in &mut test {
                item.rolls.clear();
            }
            if better(score(&test.each_ref(), &mut self.scratch)?) {
                sets.push(Combination::Set4(name));
            }
            if better(score(&test.each_ref()[..2], &mut self.scratch)?) {
                pair.push(name);
            }
        }
        for (i, &a) in pair.iter().enumerate() {
            sets.extend(pair[i + 1..].iter().map(|&b| Combination::Set22([a, b])));
        }
        Ok((sets, mains))
    }
    fn average(
        &mut self,
        set_type: Combination,
        stats: [Stat; 3],
        control: &SearchControl<'_>,
    ) -> Result<Option<Row>> {
        let (a, b) = match set_type {
            Combination::Set4(a) => (a, a),
            Combination::Set22([a, b]) => (a, b),
        };
        let mut pieces = gear(a, b, stats);
        let mut total = 0.;
        for sample in 0..BUILDS {
            if control.cancelled.load(Ordering::Acquire) {
                return Ok(None);
            }
            for piece in &mut pieces {
                self.rolls.fill(piece);
            }
            total += self
                .objective
                .exact(&pieces.each_ref(), None, &mut self.scratch)
                .map_err(|e| {
                    e.at(format!(
                        "theoretical_set.{a}.{b}.{stats:?}.sample[{sample}]"
                    ))
                })?;
        }
        Ok(Some(Row {
            set_type,
            stats,
            value: finite("theoretical_set", "mean", total / BUILDS as f64)?,
        }))
    }
}

pub(crate) fn theoretical(
    input: &Input,
    source: Option<&str>,
    goal: Option<&Value>,
    seed: Option<u64>,
    control: &SearchControl<'_>,
) -> Result<Value> {
    let name = goal.and_then(|x| x["name"].as_str());
    if matches!(
        name,
        Some("YumemizukiMizukiStellarSwirl" | "SandroneStellarSwirl")
    ) {
        return Err(Failure::unsupported("theoretical_set.goal", name.unwrap()));
    }
    let objective = Objective::compile(input, source, goal)?;
    if let Some(panel) = objective.panel_goal() {
        // Per-artifact inventory filters cannot define a population of
        // generated five-star builds. Never drop requested bounds.
        if panel.min_level.is_some_and(|level| level > 20)
            || goal.is_some_and(|g| {
                g["bounds"]
                    .as_object()
                    .is_some_and(|bounds| !bounds.is_empty())
            })
        {
            return Err(Failure::unsupported(
                "theoretical_set.goal",
                "inventory constraints",
            ));
        }
    }
    let ascending = objective.ascending();
    let seed = seed.unwrap_or_else(|| RandomState::new().hash_one("theoretical_set") >> 11);
    let mut experiment = Experiment {
        objective,
        scratch: Scratch::default(),
        rolls: Rolls(seed),
    };
    let (sets, [sand, goblet, head]) = experiment.domains()?;
    let mut progress = SearchProgress {
        candidates: sets.len() * sand.len() * goblet.len() * head.len(),
        ..Default::default()
    };
    (control.progress)(progress.clone());
    let mut last = Instant::now();
    let mut rows = Vec::new();
    'sets: for set in sets {
        for &s in &sand {
            for &g in &goblet {
                for &h in &head {
                    let Some(row) = experiment.average(set, [s, g, h], control)? else {
                        break 'sets;
                    };
                    rows.push(row);
                    progress.evaluated += 1;
                    progress.matched += 1;
                    progress.covered += 1;
                    if progress.evaluated <= 4 || last.elapsed() >= Duration::from_millis(100) {
                        (control.progress)(progress.clone());
                        last = Instant::now();
                    }
                }
            }
        }
    }
    // The legacy public API returns the largest 100 values in ascending order.
    rows.sort_by(|a, b| {
        if ascending {
            b.value.total_cmp(&a.value)
        } else {
            a.value.total_cmp(&b.value)
        }
    });
    let start = rows.len().saturating_sub(RETAIN);
    progress.complete = progress.evaluated == progress.candidates;
    progress.cancelled = !progress.complete;
    (control.progress)(progress.clone());
    let mut report = json!(progress);
    report["seed"] = json!(seed);
    report["results"] = json!(&rows[start..]);
    Ok(report)
}
