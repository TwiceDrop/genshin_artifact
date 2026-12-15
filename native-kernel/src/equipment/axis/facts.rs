//! Read the already-resolved contacts. A contribution is distinct from a
//! character hit and cannot trigger a second weapon or artifact proc.
use crate::{
    rotation::Compiled,
    special::{ImpactKind, SpecialKind},
    team::Team,
    timeline::{Element, EventKind, ManualReaction, Position, Time},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Normal,
    Charged,
    Plunge,
    Skill,
    Burst,
    Other,
}
impl Kind {
    fn of(value: &str) -> Self {
        match value.split('.').next() {
            Some("normal") => Self::Normal,
            Some("charged") => Self::Charged,
            Some("plunge") => Self::Plunge,
            Some("skill") => Self::Skill,
            Some("burst") => Self::Burst,
            _ => Self::Other,
        }
    }
}

pub(super) struct Hit {
    pub at: Position,
    pub on: bool,
    pub kind: Kind,
    pub element: Element,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Reaction {
    Frozen,
    Lunar,
    Conduct,
    Wind,
    Manual(ManualReaction),
}
impl Reaction {
    pub fn elements(self) -> [Element; 2] {
        use Element::*;
        use ManualReaction::*;
        match self {
            Self::Frozen => [Hydro, Cryo],
            Self::Lunar => [Hydro, Geo],
            Self::Conduct | Self::Manual(Superconduct) => [Cryo, Electro],
            Self::Wind => [Anemo, Cryo],
            Self::Manual(Vaporize) => [Hydro, Pyro],
            Self::Manual(Melt) => [Cryo, Pyro],
            Self::Manual(Overload) => [Pyro, Electro],
            Self::Manual(ElectroCharged) => [Hydro, Electro],
            Self::Manual(Burning) => [Pyro, Dendro],
            Self::Manual(Swirl(e)) => [Anemo, e],
            Self::Manual(Crystallize(e)) => [Geo, e],
        }
    }
    pub fn stellar(self) -> bool {
        matches!(self, Self::Conduct | Self::Wind)
    }
}

pub(super) struct Trigger {
    pub at: Position,
    pub kind: Reaction,
    pub actor: usize,
    pub active: usize,
    pub targets: Vec<usize>,
}

#[derive(Clone, Copy)]
pub(super) struct Switch {
    pub at: Position,
    pub from: usize,
    pub to: usize,
}
#[derive(Default)]
pub(super) struct Role {
    pub commands: Vec<(Position, Kind)>,
    pub hits: Vec<Hit>,
    pub lunar: Vec<Position>,
    pub conduct: Vec<Position>,
    pub wind: Vec<Position>,
    pub stars: Vec<Position>,
    pub max_energy: f64,
    pub energy: Vec<(Position, f64)>,
}
pub(super) struct Facts {
    pub roles: [Role; 4],
    pub switches: Vec<Switch>,
    pub reactions: Vec<Trigger>,
    pub first: usize,
    pub casts: Vec<(Position, usize)>,
    pub hit_order: Vec<u32>,
    pub echoes: Vec<f64>,
}

struct Echoes {
    ready: Time,
    until: Time,
    probability: f64,
    states: [f64; 5],
}
impl Echoes {
    fn normal(&mut self, at: Time, on_field: bool) -> f64 {
        if at >= self.ready {
            // Both results start the trial cooldown. Only a failed
            // on-field contact advances the probability increase.
            let mut next = [0.; 5];
            for (i, mass) in self.states.into_iter().enumerate() {
                let won = mass * (0.36 + 0.2 * i as f64).min(1.);
                next[0] += won;
                next[(i + usize::from(on_field)).min(4)] += mass - won;
            }
            self.probability = self
                .states
                .into_iter()
                .enumerate()
                .map(|(i, mass)| mass * (0.36 + 0.2 * i as f64).min(1.))
                .sum();
            self.states = next;
            self.ready = at + Time::ms(200);
            self.until = at + Time::ms(50);
        }
        if at < self.until {
            self.probability
        } else {
            0.
        }
    }
}

#[test]
fn echoes_trials_share_a_fifty_ms_window_with_a_two_hundred_ms_cooldown() {
    let mut rolls = Echoes {
        ready: Time::default(),
        until: Time::default(),
        probability: 0.,
        states: [1., 0., 0., 0., 0.],
    };
    assert_eq!(rolls.normal(Time::ms(100), true), 0.36);
    assert_eq!(rolls.normal(Time::ms(149), true), 0.36);
    assert_eq!(rolls.normal(Time::ms(150), true), 0.);
    assert_eq!(rolls.normal(Time::ms(299), true), 0.);
    // Of the first 100 attempts, 36 reset the chance while 64 advance it.
    assert!((rolls.normal(Time::ms(300), true) - 0.488).abs() < 1e-12);
}

pub(super) fn within(start: Position, now: Position, ms: u64) -> bool {
    start < now && now.time < start.time + Time::ms(ms)
}

pub(super) fn spaced(
    rows: impl Iterator<Item = Position>,
    gap_ms: u64,
) -> impl Iterator<Item = Position> {
    let mut ready = Time::default();
    rows.filter(move |p| {
        if p.time < ready {
            return false;
        }
        ready = p.time + Time::ms(gap_ms);
        true
    })
}

/// Qualifying contacts refresh all stacks; the interval applies to accepted
/// contacts even when an earlier stack has subsequently expired.
pub(super) fn stacks(
    rows: impl Iterator<Item = Position>,
    now: Position,
    ms: u64,
    cap: u8,
    gap_ms: u64,
) -> u8 {
    let mut until = Time::default();
    let mut n = 0u8;
    for at in spaced(rows.take_while(|&p| p < now), gap_ms) {
        n = if at.time >= until {
            1
        } else {
            (n + 1).min(cap)
        };
        until = at.time + Time::ms(ms);
    }
    if now.time < until {
        n
    } else {
        0
    }
}

impl Role {
    pub fn casts(&self, kind: Kind) -> impl DoubleEndedIterator<Item = Position> + '_ {
        self.commands
            .iter()
            .filter(move |(_, k)| *k == kind)
            .map(|v| v.0)
    }
    pub fn cast(&self, kind: Kind, at: Position, ms: u64) -> Option<Position> {
        self.casts(kind)
            .rev()
            .find(|&t| t <= at && at.time < t.time + Time::ms(ms))
    }
    pub fn hits(&self, kind: Kind) -> impl DoubleEndedIterator<Item = Position> + '_ {
        self.hits
            .iter()
            .filter(move |h| h.kind == kind)
            .map(|h| h.at)
    }
    pub fn hit(&self, kind: Kind, at: Position, ms: u64) -> bool {
        self.hits(kind).rev().any(|t| within(t, at, ms))
    }
    pub fn energy(&self, at: Position) -> f64 {
        let i = self.energy.partition_point(|(p, _)| *p < at);
        if i == 0 {
            self.max_energy
        } else {
            self.energy[i - 1].1
        }
    }
}

impl Facts {
    pub fn new(team: &Team, compiled: &Compiled) -> Self {
        let mut data = Self {
            roles: Default::default(),
            switches: vec![],
            reactions: vec![],
            first: compiled.initial_active,
            casts: vec![],
            hit_order: vec![0; compiled.replay.events.len()],
            echoes: vec![0.; compiled.replay.events.len()],
        };
        let mut active = data.first;
        let mut clocks: [Echoes; 4] = std::array::from_fn(|_| Echoes {
            ready: Time::default(),
            until: Time::default(),
            probability: 0.,
            states: [1., 0., 0., 0., 0.],
        });
        let mut previous = None;
        let mut ordinal = 0;
        for (index, e) in compiled.replay.events.iter().enumerate() {
            let actor = e.role;
            let at = e.at;
            let role = &mut data.roles[actor];
            let reaction = match &e.kind {
                EventKind::Command { name } => {
                    let kind = Kind::of(name);
                    role.commands.push((at, kind));
                    if kind == Kind::Skill {
                        data.casts.push((at, actor));
                    }
                    continue;
                }
                EventKind::MonaBurst { .. } => {
                    role.commands.push((at, Kind::Burst));
                    continue;
                }
                EventKind::Switch => {
                    if active != e.active {
                        data.switches.push(Switch {
                            at,
                            from: active,
                            to: e.active,
                        });
                        active = e.active;
                    }
                    continue;
                }
                EventKind::Hit { .. } | EventKind::MonaBubble => {
                    let s = compiled.segment(e).expect("resolved contact");
                    // Multiple strikes in a single frame share the public
                    // position. Keep their order for equipment reads only.
                    // A single cast may own a simultaneous ordinary and
                    // direct reaction pair. Its child strikes, in contrast,
                    // see all causal steps (applications, reaction, proc)
                    // of their preceding siblings.
                    let group = (at, actor, if at.step == 0 { s.index } else { 0 });
                    ordinal = if previous == Some(group) {
                        ordinal + 64
                    } else {
                        0
                    };
                    previous = Some(group);
                    data.hit_order[index] = ordinal;
                    let at = Position {
                        step: at.step + ordinal,
                        ..at
                    };
                    let kind = Kind::of(&s.category);
                    if kind == Kind::Normal {
                        data.echoes[index] = clocks[actor].normal(at.time, actor == e.active);
                    }
                    role.hits.push(Hit {
                        at,
                        kind,
                        on: actor == e.active,
                        element: s.element,
                    });
                    if matches!(
                        s.model.as_deref(),
                        Some("direct.stellarConduct" | "direct.stellarSwirl")
                    ) {
                        role.stars.push(at);
                    }
                    match s.model.as_deref() {
                        Some("direct.lunarCrystallize") => role.lunar.push(at),
                        Some("direct.stellarConduct" | "reaction.stellarConduct") => {
                            role.conduct.push(at)
                        }
                        Some("direct.stellarSwirl" | "reaction.stellarSwirl") => role.wind.push(at),
                        _ => (),
                    }
                    continue;
                }
                EventKind::Special(SpecialKind::Hit(hit)) => {
                    for &owner in &hit.contributors {
                        match hit.kind {
                            ImpactKind::Harmony => data.roles[owner].lunar.push(at),
                            ImpactKind::Wind | ImpactKind::Vortex => {
                                data.roles[owner].wind.push(at)
                            }
                        }
                    }
                    continue;
                }
                EventKind::Frozen => Reaction::Frozen,
                EventKind::Special(SpecialKind::LunarCrystallize { .. }) => Reaction::Lunar,
                EventKind::Special(SpecialKind::StellarConduct) => Reaction::Conduct,
                EventKind::Special(SpecialKind::StellarSwirl { .. }) => Reaction::Wind,
                EventKind::Manual { reaction, .. } => Reaction::Manual(*reaction),
                _ => continue,
            };
            if reaction.stellar() {
                role.stars.push(at);
            }
            if let Some(last) = data
                .reactions
                .last_mut()
                .filter(|h| h.at == at && h.actor == actor && h.kind == reaction)
            {
                last.targets.extend_from_slice(&e.targets);
            } else {
                data.reactions.push(Trigger {
                    at,
                    kind: reaction,
                    actor,
                    active: e.active,
                    targets: e.targets.clone(),
                });
            }
        }
        for (i, role) in data.roles.iter_mut().enumerate() {
            role.max_energy = match team.profiles[i].character.name.as_str() {
                "Skirk" => 0.,
                "Anastasya" => 50.,
                "Escoffier" | "Alyosha" => 70.,
                "Qiqi" | "Sucrose" | "Faruzan" | "Diona" => 80.,
                "YaeMiko" => 90.,
                "Furina" | "Vodyanitsa" | "Mona" | "Odette" | "Sandrone" | "Mitya" | "Valeriy"
                | "Vesna" | "Danica" | "AetherCryo" | "LumineCryo" | "Zibai" | "Columbina"
                | "Linnea" | "Illuga" => 60.,
                _ => unreachable!("validated package"),
            };
            let mut changes: Vec<_> = role
                .casts(Kind::Burst)
                .map(|p| (p, -role.max_energy))
                .collect();
            changes.extend(
                compiled
                    .energy
                    .iter()
                    .filter(|g| g.role == i)
                    .map(|g| (g.at, g.amount)),
            );
            if team.profiles[i].weapon.name == "Silverdawn" {
                let energy = 9.5 + 0.5 * team.profiles[i].weapon.refine as f64;
                changes.extend(spaced(role.stars.iter().copied(), 18000).map(|p| (p, energy)));
            }
            if matches!(
                &*team.profiles[i].weapon.name,
                "KitainCrossSpear" | "KatsuragikiriNagamasa"
            ) {
                changes.extend(spaced(role.hits(Kind::Skill), 10000).map(|p| (p, -3.)));
            }
            changes.sort_by_key(|row| row.0);
            let mut energy = role.max_energy;
            for (at, amount) in changes {
                energy = (energy + amount).clamp(0., role.max_energy);
                role.energy.push((at, energy));
            }
        }
        data
    }
    pub fn own(&self, i: usize) -> impl DoubleEndedIterator<Item = &Trigger> {
        self.reactions.iter().filter(move |h| h.actor == i)
    }
    pub fn entered(&self, at: Position) -> Time {
        self.switches
            .iter()
            .rev()
            .find(|s| s.at <= at)
            .map_or(Time::default(), |s| s.at.time)
    }
    pub fn stellar(&self, i: usize, at: Position, ms: u64, wind_only: bool) -> bool {
        let role = &self.roles[i];
        let recent = |v: &Vec<Position>| v.iter().rev().any(|&p| within(p, at, ms));
        recent(&role.wind)
            || (!wind_only && recent(&role.conduct))
            || self.own(i).rev().any(|h| {
                h.kind.stellar() && (!wind_only || h.kind == Reaction::Wind) && within(h.at, at, ms)
            })
    }
    pub fn shield(&self, compiled: &Compiled, at: Position) -> bool {
        [
            "引力干涉·护盾",
            "diona.shield",
            "danica.shield",
            "valeriy.shield",
        ]
        .iter()
        .any(|key| compiled.covered(key, at))
            || self.reactions.iter().rev().any(|h| {
                matches!(h.kind, Reaction::Manual(ManualReaction::Crystallize(_)))
                    && within(h.at, at, 15000)
            })
    }
}
