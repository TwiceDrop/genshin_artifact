use super::{after, app, grouped, Attack, Plan, Task, Timer};
use crate::rotation::{EnergyGrant, Segment};
use crate::timeline::{Element, Engine, Position, Time};

fn paws() -> crate::timeline::Application {
    grouped("diona.paws", 3, 2500)
}
pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    if r.is_cast("skill") {
        let count = if r.name() == "skill.hold" { 5 } else { 2 };
        for n in 0..count {
            p.hit(
                Attack::new(
                    r,
                    format!("claw/{n}"),
                    Time::frames(41 + n),
                    10,
                    "skill",
                    Element::Cryo,
                )
                .attachment(paws()),
            );
        }
    } else if r.is_cast("burst") {
        for n in 0..=6 {
            let delay = Time::frames(58 + 120 * n);
            p.hit(
                Attack::new(
                    r,
                    format!("bottle/{n}"),
                    delay,
                    if n == 0 { 12 } else { 13 },
                    "burst",
                    Element::Cryo,
                )
                .attachment(grouped("diona.burst", 3, 2500)),
            );
            if n > 0 {
                p.heal(i, r.at.time + delay, "diona.fog", false);
            }
        }
    } else {
        let (category, index) = super::bow(r.name());
        let mut h = Attack::new(
            r,
            r.name(),
            Time::default(),
            index,
            category,
            if index == 6 {
                Element::Cryo
            } else {
                Element::Physical
            },
        );
        if index == 6 {
            h.application = Some(app(1.0));
        }
        p.hit(h);
    }
}

#[derive(Default)]
pub(super) struct Diona {
    until: Time,
    ready: Time,
    burst: usize,
    shield: Option<usize>,
}

impl Diona {
    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        if r.is_cast("skill") {
            self.until = r.at.time + Time::ms(20000);
            let at = Position {
                time: r.at.time + Time::frames(41),
                root: r.at.root + 19,
                ..r.at
            };
            let paws = if r.name() == "skill.hold" { 5 } else { 2 };
            let duration = Time::ms((1800 + 100 * c.skill2.min(6) as u64) * paws);
            if let Some(k) = self.shield.filter(|&k| p.windows[k].covers(at)) {
                p.windows[k].close_after(at);
            }
            self.shield = Some(p.window(r.role, "diona.shield", after(at), duration));
        } else if r.is_cast("burst") {
            self.burst = i;
            if c.constellation >= 1 {
                let at = Position {
                    time: r.at.time + Time::frames(58 + 720),
                    root: r.at.root + 21,
                    ..r.at
                };
                if p.inside(at.time) {
                    p.energy.push(EnergyGrant {
                        at,
                        role: r.role,
                        action: r.id().into(),
                        amount: 15.,
                        reason: "diona.burstExpired".into(),
                    });
                }
            }
            if c.constellation >= 6 {
                for n in 0..25 {
                    let at = Position {
                        time: r.at.time + Time::frames(58 + 30 * n),
                        root: r.at.root + 9,
                        ..r.at
                    };
                    p.schedule(
                        at,
                        format!("{}/visit/{n}", r.id()),
                        Task::Glimmer(Timer::Visit(i)),
                    );
                }
            }
        }
    }
    pub fn visit(&self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize, at: Position) {
        if i != self.burst {
            return;
        }
        let role = p.roots[i].role;
        let state = engine.special.state();
        for key in [
            "visit",
            if state.radiance {
                "conduct"
            } else if state.swirl_radiance {
                "swirl"
            } else {
                ""
            },
        ] {
            if !key.is_empty() {
                p.window(
                    role,
                    &format!("diona.{key}/{}", engine.active),
                    after(at),
                    Time::ms(2000),
                );
            }
        }
    }
    pub fn coordinate(&mut self, p: &mut Plan<'_>, s: &Segment) {
        if s.at.time >= self.until || s.at.time < self.ready {
            return;
        }
        let role = p.role("Diona").unwrap();
        self.ready = s.at.time + Time::ms(3500);
        for n in 0..3 {
            let mut h = p
                .child(
                    s,
                    &format!("diona/{n}"),
                    Time::frames(10 + n),
                    role,
                    15,
                    "skill",
                    Element::Cryo,
                )
                .attachment(paws());
            p.assign_order(&mut h);
            p.follow(s, h);
        }
    }
}
