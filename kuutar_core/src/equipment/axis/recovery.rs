//! Healing artifacts own a single team-wide recorder per effect. Recording
//! takes the post-bond amount including overheal, never the HP delta.
use super::{
    facts::{spaced, Kind},
    Rules, Vitals,
};
use crate::{
    panel::{Panel, Stat::*},
    rotation::Heal,
    team::Team,
    timeline::{EndHit, Position, Time},
};

#[derive(Clone, Copy)]
pub(crate) enum Change {
    Bond(f64),
    Marks,
    Theme,
    Share(bool),
    Sword { black: bool, event: usize },
}

impl Vitals {
    pub(crate) fn share(&mut self, at: Position, key: bool, panel: &Panel, rank: u8) {
        let step = rank as f64;
        if key {
            self.share = panel[HP] * (0.0015 + 0.0005 * step);
            self.share_until = at.time + Time::ms(20000);
        } else {
            let gain = 0.06 + 0.02 * step;
            self.share = (panel[DEF] / 1000. * gain).min(gain * 3.2);
            self.share_until = at.time + Time::ms(15000);
        }
    }
    pub(crate) fn theme(&mut self, at: Position, index: u8) {
        self.theme = index;
        self.theme_until = at.time + Time::ms(10000);
    }
    pub(crate) fn consume(&mut self, at: Position) {
        if self.mark_ready > at.time {
            return;
        }
        let n = self.mark_until.iter().filter(|&&t| t > at.time).count() as u8;
        if n != 0 {
            self.mark_until = Default::default();
            self.mark_ready = at.time + Time::ms(15000);
            self.marks.count = n;
            self.marks.until = at.time + Time::ms(10000);
        }
    }
    pub(crate) fn bond(&mut self, at: Position, max: f64, ratio: f64) {
        let added = (ratio * max).min(2. * max - self.bond);
        self.bond += added;
        self.incurred += added;
        self.bond_ratio = self.bond / max;
        self.changes.gain(at, 300, 6000, 3);
    }
    pub(crate) fn absorb(&mut self, at: Position, max: f64, raw: f64) -> f64 {
        let paid = raw.min(self.bond);
        if paid > 0. {
            self.bond -= paid;
            self.bond_ratio = self.bond / max;
            self.changes.gain(at, 300, 6000, 3);
            if self.bond == 0. {
                self.clear_until = at.time + Time::ms(15000);
                self.cleared = self.incurred;
                self.incurred = 0.;
            }
        }
        raw - paid
    }
}

pub(crate) fn healed(state: &mut [Vitals; 4], at: Position, healer: usize, recipients: [bool; 4]) {
    let singer = &mut state[healer];
    singer.hymn_until.rotate_left(1);
    singer.hymn_until[2] = at.time + Time::ms(10000);
    for (i, received) in recipients.into_iter().enumerate() {
        if i == healer || received {
            state[healer].sweet_until[i] = at.time + Time::ms(3000);
            state[i].mark_until.rotate_left(1);
            state[i].mark_until[2] = at.time + Time::ms(30000);
        }
        if received {
            state[i].healed_until = at.time + Time::ms(8000);
        }
    }
}

impl Rules {
    pub(crate) fn changes(
        &self,
        compiled: &crate::rotation::Compiled,
        mut emit: impl FnMut(Position, usize, Change),
    ) {
        for (i, w) in self.weapons.iter().enumerate() {
            let role = &self.facts.roles[i];
            let name = w.weapon.name.as_str();
            match name {
                "KeyOfKhajNisut" | "PeakPatrolSong" => {
                    let key = name == "KeyOfKhajNisut";
                    let mut until = Time::default();
                    let mut count = 0;
                    let record = |p: Position| {
                        count = if until <= p.time { 1 } else { count + 1 };
                        until = p.time + Time::ms(if key { 20000 } else { 6000 });
                        if count >= if key { 3 } else { 2 } {
                            emit(
                                Position {
                                    step: p.step + 1,
                                    ..p
                                },
                                i,
                                Change::Share(key),
                            );
                        }
                    };
                    if key {
                        let hits = role
                            .hits
                            .iter()
                            .filter(|h| h.on && h.kind == Kind::Skill)
                            .map(|h| h.at);
                        spaced(hits, 300).for_each(record);
                    } else {
                        self.facts.peaks(i).for_each(record);
                    }
                }
                "TheWidsith" => {
                    for t in spaced(
                        self.facts
                            .switches
                            .iter()
                            .filter(|s| s.to == i)
                            .map(|s| s.at),
                        30000,
                    ) {
                        emit(t, i, Change::Theme);
                    }
                }
                "TheDockhandsAssistant" | "ProspectorsDrill" | "PortablePowerSaw" => {
                    for &(p, k) in &role.commands {
                        if matches!(k, Kind::Skill | Kind::Burst) {
                            emit(p, i, Change::Marks);
                        }
                    }
                }
                "FinaleOfTheDeep" | "FlowingPurity" => {
                    for p in spaced(role.casts(Kind::Skill), 10000) {
                        emit(
                            p,
                            i,
                            Change::Bond(if name == "FinaleOfTheDeep" {
                                0.25
                            } else {
                                0.24
                            }),
                        );
                    }
                }
                "CrimsonMoonsSemblance" => {
                    for p in spaced(
                        role.hits
                            .iter()
                            .filter(|h| h.on && h.kind == Kind::Charged)
                            .map(|h| h.at),
                        14000,
                    ) {
                        emit(
                            Position {
                                step: p.step + 1,
                                ..p
                            },
                            i,
                            Change::Bond(0.18),
                        );
                    }
                }
                "TheBlackSword" | "PrizedIsshinBlade" => {
                    let black = name == "TheBlackSword";
                    for (event, e) in compiled
                        .replay
                        .events
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| e.role == i && e.active == i && e.is_character_hit())
                    {
                        let s = compiled.segment(e).unwrap();
                        if matches!(s.category.as_str(), "normal" | "charged")
                            || !black && s.category == "plunge"
                        {
                            emit(
                                Position {
                                    step: e.at.step + 1,
                                    ..e.at
                                },
                                i,
                                Change::Sword { black, event },
                            );
                        }
                    }
                }
                _ => (),
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Recordings {
    waves: Vec<(Time, f64)>,
    pub bubbles: Vec<(Time, usize, f64)>,
    ready: [Time; 4],
}

impl Recordings {
    pub(crate) fn record(&mut self, source: &Panel, role: usize, at: Position, amount: f64) {
        match source.sets.full() {
            "SongOfDaysPast" => {
                if let Some((_, total)) = self.waves.last_mut().filter(|(end, _)| at.time < *end) {
                    *total += amount;
                } else {
                    self.waves.push((at.time + Time::ms(6000), amount));
                }
            }
            "OceanHuedClam" => {
                if let Some((_, owner, total)) =
                    self.bubbles.last_mut().filter(|(end, _, _)| at.time < *end)
                {
                    if *owner == role {
                        *total += amount;
                    }
                } else if self.ready[role] <= at.time {
                    self.ready[role] = at.time + Time::ms(3500);
                    self.bubbles.push((at.time + Time::ms(3000), role, amount));
                }
            }
            _ => (),
        }
    }

    pub(crate) fn song(&self) -> Song<'_> {
        Song {
            waves: &self.waves,
            until: Time::default(),
            remaining: 0,
            flat: 0.,
        }
    }
}

pub(crate) struct Song<'a> {
    waves: &'a [(Time, f64)],
    until: Time,
    remaining: usize,
    flat: f64,
}

impl Song<'_> {
    pub(crate) fn use_hit(
        &mut self,
        at: Position,
        on: bool,
        category: &str,
        targets: usize,
    ) -> (usize, f64) {
        while let Some(&(end, recorded)) = self.waves.first().filter(|(end, _)| *end <= at.time) {
            self.waves = &self.waves[1..];
            self.until = end + Time::ms(10000);
            self.remaining = 5;
            self.flat = 0.08 * recorded.min(15000.);
        }
        if !on
            || self.until <= at.time
            || !matches!(
                category,
                "normal" | "charged" | "plunge" | "skill" | "burst"
            )
        {
            return (0, 0.);
        }
        let used = self.remaining.min(targets);
        self.remaining -= used;
        (used, self.flat)
    }
}

impl Rules {
    /// Generate equipment healing on the cast clock. A switch can precede
    /// a tick at the same timestamp, so retain the cast's root order.
    pub(crate) fn heals(&self, team: &Team, p: &[Panel; 4], end: Time, mut emit: impl FnMut(Heal)) {
        for (i, role) in self.facts.roles.iter().enumerate() {
            let doctor = p[i].has_four_piece("TravelingDoctor");
            let amber = team.profiles[i].weapon.name == "PrototypeAmber";
            if !doctor && !amber {
                continue;
            }
            for cast in role.casts(Kind::Burst) {
                let mut schedule = |offset, root, healing: &str, recipients| {
                    let at = Position {
                        time: cast.time + Time::ms(offset),
                        root: cast.root + root,
                        ..cast
                    };
                    if at.time < end
                        || at.time == end && team.rotation.axis.end_hit == EndHit::Include
                    {
                        emit(Heal {
                            at,
                            role: i,
                            healing: healing.into(),
                            recipients,
                            action: healing.into(),
                        });
                    }
                };
                // The burst proc precedes the character's first heal, even
                // if both are recorded at the same wall-clock timestamp.
                if doctor {
                    schedule(0, 9, "traveling_doctor", vec![i]);
                }
                if amber {
                    for delay in [2000, 4000, 6000] {
                        schedule(delay, 50, "prototype_amber", vec![0, 1, 2, 3]);
                    }
                }
            }
        }
    }
}
