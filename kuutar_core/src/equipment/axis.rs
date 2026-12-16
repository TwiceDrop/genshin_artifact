//! An action build takes its coverage from the resolved combat timeline.
//! Fixed set effects still come from the same tables as single-character hits.
mod damage;
mod facts;
pub(crate) mod recovery;
mod royal;
mod sets;
#[cfg(test)]
mod tests;
mod weapons;
pub(crate) use damage::Pulse;
pub(super) use weapons::timed;

use crate::{
    panel::Panel,
    rotation::{catalog, Compiled},
    team::{Health, Team},
    timeline::{Element, Position, Time},
    Result,
};
use facts::{Facts, Kind};

pub(crate) struct Rules {
    facts: Facts,
    elements: [Element; 4],
    moon: u8,
    weapons: [weapons::Spec; 4],
    timed: bool,
    pub(crate) pulses: Vec<Pulse>,
}

#[derive(Clone, Copy, Default, Debug)]
struct Clock {
    ready: Time,
    until: Time,
    count: u8,
}
impl Clock {
    fn gain(&mut self, at: Position, gap: u64, duration: u64, cap: u8) {
        if at.time >= self.ready {
            self.count = if at.time < self.until {
                (self.count + 1).min(cap)
            } else {
                1
            };
            self.ready = at.time + Time::ms(gap);
            self.until = at.time + Time::ms(duration);
        }
    }
    fn value(&self, at: Position) -> f64 {
        if at.time < self.until {
            self.count as f64
        } else {
            0.
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
struct Decreases {
    start: Option<Position>,
    ready: Time,
    count: u8,
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Vitals {
    hunter: Clock,
    decreases: Decreases,
    own: Clock,
    others: Clock,
    front: Clock,
    marks: Clock,
    mark_until: [Time; 3],
    mark_ready: Time,
    sweet_until: [Time; 4],
    healed_until: Time,
    hymn_until: [Time; 3],
    bond: f64,
    bond_ratio: f64,
    incurred: f64,
    changes: Clock,
    cleared: f64,
    clear_until: Time,
    theme: u8,
    theme_until: Time,
    share: f64,
    share_until: Time,
}

impl Vitals {
    fn hymn(&self, at: Position) -> f64 {
        self.hymn_until.iter().filter(|&&t| t > at.time).count() as f64
    }
}

impl Rules {
    pub(crate) fn physical(&self, target: usize, at: Position, stellar: f64) -> f64 {
        let superconduct = self.facts.reactions.iter().rev().any(|h| {
            h.kind == facts::Reaction::Manual(crate::timeline::ManualReaction::Superconduct)
                && h.targets.contains(&target)
                && facts::within(h.at, at, 12000)
        });
        if superconduct {
            stellar.max(0.4)
        } else {
            stellar
        }
    }

    pub(crate) fn time(&self, at: Position, event: usize) -> Position {
        Position {
            step: at.step + self.facts.hit_order[event],
            ..at
        }
    }

    pub(crate) fn echoes(&self, event: usize, p: &mut Panel) {
        if p.has_four_piece("EchoesOfAnOffering") {
            p.add(
                "EchoesOfAnOffering",
                crate::panel::Stat::ExtraDmgBase,
                p[crate::panel::Stat::ATK] * 0.7 * self.facts.echoes[event],
            );
        }
    }

    pub(crate) fn new(team: &Team, compiled: &Compiled, elements: [Element; 4]) -> Self {
        let facts = Facts::new(team, compiled);
        let moon = team
            .rotation
            .characters
            .iter()
            .filter(|c| catalog()[&c.name].moonsign)
            .count()
            .min(2) as u8;
        let weapons = std::array::from_fn(|i| weapons::Spec::new(team, i));
        let timed = weapons
            .iter()
            .any(|w| w.timed || w.weapon.name == "ThrillingTalesOfDragonSlayers");
        let pulses = damage::compile(team, &facts, compiled);
        Self {
            facts,
            elements,
            moon,
            weapons,
            timed,
            pulses,
        }
    }

    pub(crate) fn health(
        &self,
        p: &[Panel; 4],
        now: &mut Health,
        before: &Health,
        at: Position,
        active: usize,
    ) {
        for (i, panel) in p.iter().enumerate() {
            let delta = now.ratios[i] - before.ratios[i];
            if delta == 0. {
                continue;
            }
            for (owner, vitals) in now.equipment.iter_mut().enumerate() {
                if self.weapons[owner].weapon.name == "SplendorOfTranquilWaters" {
                    if owner == i {
                        vitals.own.gain(at, 200, 6000, 3);
                    } else {
                        vitals.others.gain(at, 200, 6000, 2);
                    }
                }
            }
            let vitals = &mut now.equipment[i];
            if i == active {
                vitals.front.gain(at, 300, 4000, 3);
            }
            if i == active && panel.has_four_piece("MarechausseeHunter") {
                vitals.hunter.gain(at, 0, 5000, 3);
            }
            if delta < 0. && panel.has_four_piece("VermillionHereafter") {
                if let Some(burst) = self.facts.roles[i].cast(Kind::Burst, at, 16000) {
                    let d = &mut vitals.decreases;
                    if d.start != Some(burst) {
                        *d = Decreases {
                            start: Some(burst),
                            ..Default::default()
                        };
                    }
                    if d.ready <= at.time {
                        d.count = (d.count + 1).min(4);
                        d.ready = at.time + Time::ms(800);
                    }
                }
            }
        }
    }

    pub(crate) fn base(
        &self,
        team: &Team,
        compiled: &Compiled,
        p: &mut [Panel; 4],
        at: Position,
        hp: Health,
    ) -> Result<()> {
        let active = p
            .iter()
            .any(|s| !s.sets.full().is_empty() || s.sets.pair("TravelingDoctor"));
        if active {
            self.set_panels(compiled, p, at, hp);
        }
        if self.timed {
            self.weapon_panels(team, compiled, p, at, hp)?;
        } else if active {
            for panel in p {
                panel.finish()?;
            }
        }
        Ok(())
    }
}

pub(super) fn automatic(name: &str) -> bool {
    matches!(
        name,
        "TenacityOfTheMillelith"
            | "NoblesseOblige"
            | "ScrollOfTheHeroOfCinderCity"
            | "Instructor"
            | "SongOfDaysPast"
            | "ArchaicPetra"
            | "ViridescentVenerer"
            | "DeepwoodMemories"
            | "GoldenTroupe"
            | "BlizzardStrayer"
            | "FinaleOfTheDeepGalleries"
            | "MarechausseeHunter"
            | "DesertPavilionChronicle"
            | "RealmMirrorNight"
            | "SpinMoonSerenade"
            | "ObsidianCodex"
            | "HeavensGift"
            | "HeartOfTheFurnace"
            | "ScarletProof"
            | "VourukashasGlow"
            | "HeartOfDepth"
            | "MartialArtist"
            | "GildedDreams"
            | "HuskOfOpulentDreams"
            | "PaleFlame"
            | "VermillionHereafter"
            | "NymphsDream"
            | "NighttimeWhispersInTheEchoingWoods"
            | "FragmentOfHarmonicWhimsy"
            | "LongNightsOath"
            | "RetracingBolide"
            | "CrimsonWitchOfFlames"
            | "ShimenawasReminiscence"
            | "UnfinishedReverie"
            | "EchoesOfAnOffering"
            | "FlowerOfParadiseLost"
            | "Lavawalker"
            | "Thundersoother"
            | "AubadeOfMorningstarAndMoon"
            | "ADayCarvedFromRisingWinds"
            | "DisenchantmentInDeepShadow"
            | "EpochalAdvent"
            | "Berserker"
    )
}
