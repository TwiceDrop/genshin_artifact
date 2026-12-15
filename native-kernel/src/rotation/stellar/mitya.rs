use super::{after, app, grouped, Attack, Plan, Task, Timer, CONDUCT};
use crate::rotation::{Resource, Roll};
use crate::special::{BeaconGrant, CoreMode, SpecialKind};
use crate::timeline::{Element, Engine, Event, EventKind, Position, Time};
use serde_json::json;

const STEADY: [f64; 15] = [
    0.72, 0.774, 0.828, 0.9, 0.954, 1.008, 1.08, 1.152, 1.224, 1.296, 1.368, 1.44, 1.53, 1.62, 1.71,
];

pub(in crate::rotation) enum Tick {
    Core(u64),
    Expire,
    Burst(String),
    Pulse(u64, String),
}

#[derive(Default)]
pub(super) struct Mitya {
    mode: Option<CoreMode>,
    until: Time,
    recast_ready: Time,
    recast_until: Time,
    core: usize,
    channel: Option<usize>,
    consumed: u8,
    serial: std::collections::HashMap<(usize, &'static str), usize>,
}

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    let index = match r.name() {
        "normal.1" => 0,
        "normal.2" => 1,
        "normal.3" => 2,
        "plunge.collision" => 4,
        "plunge.low" => 5,
        "plunge" => 6,
        _ => return,
    };
    let mut h = Attack::new(
        r,
        r.name(),
        Time::default(),
        index,
        if index < 3 { "normal" } else { "plunge" },
        Element::Electro,
    );
    h.application = match index {
        0..=2 => Some(grouped("mitya.normal", 3, 2500)),
        4 => None,
        _ => Some(app(1.0)),
    };
    p.hit(h);
}

fn schedule(p: &mut Plan<'_>, i: usize, at: Position, tick: Tick) {
    let r = &p.roots[i];
    let name = match tick {
        Tick::Core(_) => "core",
        Tick::Expire => "expire",
        Tick::Burst(_) => "burst",
        Tick::Pulse(_, _) => "pulse",
    };
    p.schedule(
        at,
        format!("{}/mitya/{name}", r.id()),
        Task::Stellar(Timer::Mitya(i, tick)),
    );
}

fn record(p: &mut Plan<'_>, i: usize, at: Position, before: u8, after: u8, reason: &str) {
    p.resources.push(Resource {
        at,
        role: p.role("Mitya").unwrap(),
        action: p.roots[i].id().into(),
        resource: "mitya.beacons".into(),
        before: before.into(),
        after: after.into(),
        reason: reason.into(),
        enabled: true,
    });
}

impl Mitya {
    pub fn interrupt(&mut self, p: &mut Plan<'_>, at: Position) {
        if let Some(i) = self.channel.take() {
            p.completions[i] = p.completions[i].min(at.time);
        }
    }
    fn star(&mut self, p: &mut Plan<'_>, i: usize, at: Position, kind: &'static str, n: u8) {
        if n == 0 {
            return;
        }
        let role = p.role("Mitya").unwrap();
        let c = &p.rotation.characters[role];
        // Refund-dependent shots from another action must never renumber
        // the selected segment in this one.
        let serial = self.serial.entry((i, kind)).or_default();
        *serial += 1;
        let category = match kind {
            "gradient" => "charged",
            "c4" => "other",
            _ => "skill",
        };
        let mut h = Attack::new(
            &p.roots[i],
            format!("mitya/{kind}/{serial}"),
            Time::default(),
            8,
            category,
            Element::Electro,
        )
        .at(Position {
            root: at.root + 20,
            ..after(at)
        })
        .model(CONDUCT);
        h.data.role = role;
        h.data.state = json!({
            "mityaKind":kind,"mityaCount":n,"stellarScaling":"em",
            "stellarRatio":crate::branches::mitya_stellar_ratio(kind,c)*f64::from(n),
            "stellarIndependent":if c.constellation>=6&&self.mode==Some(CoreMode::Steady){1.15}else{1.0},
        });
        p.hit(h);
    }
    fn consume(&mut self, p: &mut Plan<'_>, i: usize, at: Position, n: u8) {
        let total = self.consumed + n;
        self.consumed = total % 5;
        let role = p.role("Mitya").unwrap();
        if p.rotation.characters[role].constellation >= 4 && at.time < self.until {
            self.star(p, i, at, "c4", total / 5);
        }
    }
    fn detonate(&mut self, p: &mut Plan<'_>, engine: &mut Engine<'_>, i: usize, at: Position) {
        let held = engine.special.spend_beacons(u8::MAX);
        if held == 0 {
            return;
        }
        self.star(p, i, at, "detonation", held);
        self.consume(p, i, at, held);
        record(p, i, at, held, 0, "detonation");
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, engine: &mut Engine<'_>, i: usize, key: &str) {
        let r = &p.roots[i];
        self.interrupt(p, r.at);
        let c = &p.rotation.characters[r.role];
        let t = r.at.time;
        let due = |ms, delta| Position {
            time: t + Time::ms(ms),
            root: r.at.root + delta,
            ..r.at
        };
        let live = engine.special.state().mitya.unwrap();
        match r.name() {
            "skill" | "skill.hold" => {
                if t < self.recast_until {
                    if r.name() == "skill" && t >= self.recast_ready {
                        let mode = if live.mode == Some(CoreMode::Overload) {
                            CoreMode::Steady
                        } else {
                            CoreMode::Overload
                        };
                        self.mode = Some(mode);
                        self.recast_ready = t + Time::ms(1500);
                        engine.special.set_mitya_core(mode, self.until);
                    }
                    return;
                }
                if live.mode == Some(CoreMode::Steady) {
                    self.detonate(p, engine, i, r.at);
                }
                let (ms, mode, index) = if r.name() == "skill.hold" {
                    (700, CoreMode::Overload, 10)
                } else {
                    (300, CoreMode::Steady, 9)
                };
                self.mode = Some(mode);
                self.until = t + Time::ms(ms + 25000);
                self.core = i;
                self.recast_ready = t + Time::ms(1500);
                self.recast_until = t + Time::ms(6000);
                engine.special.set_mitya_core(mode, self.until);
                p.hit(
                    Attack::new(r, "skill", Time::ms(ms), index, "skill", Element::Electro)
                        .attachment(app(1.0)),
                );
                schedule(p, i, due(ms, 10), Tick::Core(0));
                schedule(p, i, due(ms + 25000, 10), Tick::Expire);
                if c.constellation >= 1 {
                    engine.special.grant_beacons(key, r.at, BeaconGrant::Skill);
                }
            }
            "burst" => {
                p.hit(
                    Attack::new(r, "burst", Time::ms(2200), 14, "burst", Element::Electro)
                        .attachment(app(2.0)),
                );
                schedule(p, i, due(2200, 30), Tick::Burst(key.into()));
            }
            "charged" => {
                self.channel = Some(i);
                if live.mode == Some(CoreMode::Overload) && live.beacons > 0 {
                    p.hit(
                        Attack::new(r, "gradient", Time::ms(500), 7, "charged", Element::Electro)
                            .attachment(grouped("mitya.gradient", 3, 2500)),
                    );
                    let mut n = 0;
                    while Time::ms(500 + 450 * n) <= r.offset {
                        schedule(p, i, due(500 + 450 * n, 30), Tick::Pulse(n, key.into()));
                        n += 1;
                    }
                } else {
                    p.hit(
                        Attack::new(r, "charged", Time::ms(1000), 3, "charged", Element::Electro)
                            .attachment(app(1.0)),
                    );
                }
            }
            _ => {}
        }
    }
    pub fn timer(
        &mut self,
        p: &mut Plan<'_>,
        engine: &mut Engine<'_>,
        i: usize,
        at: Position,
        tick: Tick,
    ) {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        let live = engine.special.state().mitya.unwrap();
        match tick {
            Tick::Burst(key) => engine.special.grant_beacons(&key, at, BeaconGrant::Burst),
            Tick::Core(n) if i == self.core && at.time < self.until => {
                if live.mode == Some(CoreMode::Steady) {
                    let mut h = Attack::new(
                        r,
                        format!("core/{n}"),
                        Time::default(),
                        11,
                        "skill",
                        Element::Electro,
                    )
                    .at(Position {
                        root: at.root + 20,
                        ..after(at)
                    })
                    .attachment(grouped("mitya.core", 3, 2500));
                    h.data.state = json!({"mityaSteady":true,"ratio":STEADY[c.skill2]*if c.constellation>=6{1.15}else{1.0}});
                    p.hit(h);
                }
                schedule(
                    p,
                    i,
                    Position {
                        time: at.time + Time::ms(1500),
                        root: at.root + 10,
                        ..at
                    },
                    Tick::Core(n + 1),
                );
            }
            Tick::Expire if i == self.core => {
                if self.mode == Some(CoreMode::Steady) {
                    self.detonate(p, engine, i, at);
                }
                self.mode = None;
            }
            Tick::Pulse(n, key)
                if self.channel == Some(i)
                    && engine.active == r.role
                    && live.mode == Some(CoreMode::Overload)
                    && live.beacons > 0 =>
            {
                self.star(p, i, at, "gradient", 1);
                let spent = engine.special.spend_beacons(1);
                self.consume(p, i, at, spent);
                if c.constellation >= 6 {
                    let taken = p.refunds.get(p.rolls.len()).copied().unwrap_or(false);
                    p.rolls.push(Roll {
                        key: format!("mitya.refund/{}/pulse/{n}", r.id()),
                        probability: 0.34,
                        taken,
                    });
                    if taken {
                        engine.special.grant_beacons(&key, at, BeaconGrant::Refund);
                    }
                }
                record(
                    p,
                    i,
                    at,
                    live.beacons,
                    engine.special.state().mitya.unwrap().beacons,
                    "gradient",
                );
            }
            _ => {}
        }
    }
    pub fn event(&mut self, p: &mut Plan<'_>, e: &Event) {
        if let EventKind::Special(SpecialKind::BeaconGained {
            before,
            after,
            overflow,
            ..
        }) = e.kind
        {
            let i = p
                .roots
                .iter()
                .position(|r| r.id() == e.action)
                .expect("beacon root");
            record(p, i, e.at, before, after, "gain");
            self.star(p, i, e.at, "overflow", overflow);
            self.consume(p, i, e.at, overflow);
        }
    }
}
