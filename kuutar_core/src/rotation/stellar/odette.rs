use super::{after, app, grouped, Attack, Plan, Task, Timer, CONDUCT, SWIRL};
use crate::rotation::{Resource, Segment};
use crate::timeline::{Element, Engine, Event, Position, Time};
use serde_json::json;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Tick {
    Summon(bool),
    Dance(bool),
    Transfer(Time, u64),
}

#[derive(Default)]
pub(super) struct Odette {
    recast: Time,
    until: Time,
    upgrade: Time,
    c4: Time,
    dance: usize,
    transfer: usize,
    next: bool,
    serial: usize,
    own: u8,
    other: u8,
}

fn schedule(p: &mut Plan<'_>, i: usize, time: Time, tick: Tick) {
    let r = &p.roots[i];
    let at = Position {
        time,
        root: r.at.root + 10,
        order: 0,
        step: 0,
    };
    p.schedule(
        at,
        format!("{}/{tick:?}", r.id()),
        Task::Stellar(Timer::Odette(i, tick)),
    );
}

fn star(mut h: Attack, swirl: bool) -> Attack {
    if swirl {
        h.data.index += 1;
        h.model(SWIRL)
    } else {
        h.model(CONDUCT)
    }
}

impl Odette {
    pub fn cast(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize) {
        let r = &p.roots[i];
        let t = r.at.time;
        let c = &p.rotation.characters[r.role];
        if r.is_cast("skill") {
            if t < self.recast {
                self.recast = Time::default();
                self.dance = i;
                self.serial = 0;
                for (n, frame) in [11, 20, 28].into_iter().enumerate() {
                    p.hit(
                        Attack::new(
                            r,
                            format!("coda/{n}"),
                            Time::frames(frame),
                            11,
                            "skill",
                            Element::Cryo,
                        )
                        .attachment(grouped("odette.coda", 4, 3000)),
                    );
                }
                let h = Attack::new(r, "coda-star", Time::frames(62), 12, "skill", Element::Cryo);
                p.hit(star(h, engine.special.state().swirl_radiance));
                schedule(p, i, t + Time::frames(114), Tick::Dance(false));
                p.completions[i] = t + Time::frames(if c.constellation >= 4 { 67 } else { 62 });
            } else {
                self.recast = t + Time::ms(6000);
                p.hit(
                    Attack::new(r, "skill", Time::frames(23), 10, "skill", Element::Cryo)
                        .attachment(app(1.0)),
                );
                schedule(p, i, t + Time::frames(23), Tick::Summon(false));
                p.completions[i] = t + Time::frames(23);
            }
        } else if r.is_cast("burst") {
            self.recast = t + Time::ms(6000);
            schedule(p, i, t + Time::frames(1), Tick::Summon(true));
            for (n, frame) in [112, 128, 140].into_iter().enumerate() {
                let mut h = Attack::new(
                    r,
                    format!("burst/{n}"),
                    Time::frames(frame),
                    20,
                    "burst",
                    Element::Cryo,
                )
                .attachment(app(1.0));
                h.data.talent_share = 1.0 / 3.0;
                p.hit(h);
            }
            p.hit(
                Attack::new(
                    r,
                    "burst-final",
                    Time::frames(144),
                    21,
                    "burst",
                    Element::Cryo,
                )
                .attachment(app(1.0)),
            );
        }
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, active: usize, at: Position, i: usize, tick: Tick) {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        let t = at.time;
        let max = if c.constellation >= 1 { 6 } else { 4 };
        match tick {
            Tick::Summon(refresh) => {
                if !refresh || t >= self.until {
                    p.resources.push(Resource {
                        role: r.role,
                        at: after(at),
                        action: r.id().to_owned(),
                        resource: "odette.splendor".into(),
                        reason: "华彩重置".into(),
                        before: f64::from(self.other),
                        after: 0.,
                        enabled: true,
                    });
                    self.own = if c.talent1() { max } else { 0 };
                    self.other = 0;
                    self.next = false;
                    self.upgrade = Time::default();
                    self.transfer = i;
                    if c.talent1() {
                        schedule(p, i, t + Time::frames(59), Tick::Transfer(t, 1));
                    }
                }
                self.until = t + Time::ms(20000);
                self.dance = i;
                self.serial = 0;
                p.window(r.role, "odette.double", after(at), Time::ms(20000));
                schedule(
                    p,
                    i,
                    t + Time::frames(if refresh { 252 } else { 134 }),
                    Tick::Dance(self.next),
                );
            }
            Tick::Transfer(origin, n)
                if self.transfer == i && t < self.until && self.other < max =>
            {
                let before = self.other;
                if active != r.role {
                    let count = self.own.min(if c.constellation >= 1 { 2 } else { 1 });
                    self.other += count;
                    if c.constellation < 6 {
                        self.own -= count;
                    }
                }
                p.resources.push(Resource {
                    role: r.role,
                    at: after(at),
                    action: r.id().to_owned(),
                    resource: "odette.splendor".into(),
                    reason: "华彩转移".into(),
                    before: f64::from(before),
                    after: f64::from(self.other),
                    enabled: true,
                });
                schedule(
                    p,
                    i,
                    origin + Time::frames((n + 1) * 237 / 4),
                    Tick::Transfer(origin, n + 1),
                );
            }
            Tick::Dance(wing) if self.dance == i && t < self.until => {
                let h = Attack::new(
                    r,
                    format!("dance/{}", self.serial),
                    Time::default(),
                    if wing { 17 } else { 14 },
                    "skill",
                    Element::Cryo,
                )
                .at(after(at))
                .attachment(app(1.0));
                p.hit(h);
                self.serial += 1;
                self.next = !wing;
                schedule(
                    p,
                    i,
                    t + Time::frames(if wing { 125 } else { 109 }),
                    Tick::Dance(!wing),
                );
            }
            _ => {}
        }
    }
    pub fn before(&mut self, p: &mut Plan<'_>, h: &mut Attack) {
        let s = &mut h.data;
        let Some(role) = p.role("Odette") else { return };
        if s.role == role {
            if s.index == 21 {
                p.window(role, "odette.dream", s.at, Time::ms(20000));
            }
        }
        if s.at.time < self.until {
            s.state["odetteSplendor"] = json!(if s.role == role { self.own } else { self.other });
        }
    }
    fn c4(&mut self, p: &mut Plan<'_>, s: &Segment, role: usize, swirl: bool) {
        if s.at.time < self.c4 || p.rotation.characters[role].constellation < 4 {
            return;
        }
        self.c4 = s.at.time + Time::ms(3500);
        let hit = p.child(
            s,
            "odette.c4",
            Time::frames(5),
            role,
            24,
            "other",
            Element::Cryo,
        );
        p.follow(s, star(hit, swirl));
    }
    pub fn after(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &Attack) {
        let s = &h.data;
        let Some(role) = p.role("Odette") else { return };
        let state = engine.special.state();
        if s.role == role {
            if matches!(s.index, 12 | 13) {
                self.upgrade = s.at.time + Time::ms(20000);
                let c = &p.rotation.characters[role];
                if c.constellation >= 1 {
                    let hit = p.child(s, "c1", Time::default(), role, 22, "skill", Element::Cryo);
                    p.follow(s, star(hit, state.swirl_radiance));
                }
                if c.constellation >= 4 {
                    let i = p.roots.iter().position(|r| r.id() == s.action).unwrap();
                    p.completions[i] = if s.at.time >= self.c4 {
                        s.at.time + Time::frames(5)
                    } else {
                        s.at.time
                    };
                }
            }
            if matches!(s.index, 14 | 17)
                && s.at.time < self.upgrade
                && (state.radiance || state.swirl_radiance)
            {
                let hit = p.child(
                    s,
                    "star",
                    Time::default(),
                    role,
                    s.index + 1,
                    "skill",
                    Element::Cryo,
                );
                p.hit(star(hit, state.swirl_radiance));
            }
            if matches!(s.index, 24 | 25) {
                return;
            }
        }
        if matches!(s.model.as_deref(), Some(CONDUCT | SWIRL)) {
            self.c4(p, s, role, state.swirl_radiance);
        }
    }
    pub fn wind(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, e: &Event) {
        let Some(role) = p.role("Odette") else { return };
        if e.at.time < self.c4 || p.rotation.characters[role].constellation < 4 {
            return;
        }
        self.c4 = e.at.time + Time::ms(3500);
        let r = p.roots.iter().find(|r| r.id() == e.action).unwrap();
        let mut h = Attack::new(
            r,
            format!("{}/odette.c4", e.id),
            Time::default(),
            24,
            "other",
            Element::Cryo,
        )
        .at(Position {
            time: e.at.time + Time::frames(5),
            step: 0,
            ..e.at
        });
        h.data.role = role;
        p.hit(star(h, engine.special.state().swirl_radiance));
    }
}
