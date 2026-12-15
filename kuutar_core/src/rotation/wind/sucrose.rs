use super::{after, app, grouped, Attack, Plan, Task, Timer};
use crate::special::SpecialKind;
use crate::timeline::{Element, Engine, Event, EventKind, ManualReaction, Position, Time};

#[derive(Default)]
pub(super) struct Sucrose {
    token: usize,
    until: Time,
    absorbed: Option<Element>,
    bonus: Option<usize>,
}

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    if r.name() == "burst" {
        return;
    }
    let (category, index) = if r.name() == "skill" {
        ("skill", 8)
    } else {
        crate::rotation::freeze::normal(r.name(), 4)
    };
    let mut h = Attack::new(r, r.name(), r.offset, index, category, Element::Anemo);
    h.application = match index {
        0..=3 => Some(grouped("sucrose.normal", 3, 2500)),
        5 => None,
        _ => Some(app(1.0)),
    };
    p.hit(h);
}

impl Sucrose {
    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        if r.name() != "burst" {
            return;
        }
        self.token = i;
        let count = if p.rotation.characters[r.role].constellation >= 2 {
            4
        } else {
            3
        };
        if let Some(index) = self
            .bonus
            .take()
            .filter(|&index| p.windows[index].covers(r.at))
        {
            p.windows[index].close_after(r.at);
        }
        self.until = r.at.time + Time::frames(47 + 120 * count);
        self.absorbed = None;
        for n in 0..count {
            let at = Position {
                time: r.at.time + Time::frames(137 + n * 120),
                root: r.at.root + 20,
                ..r.at
            };
            p.schedule(
                at,
                format!("{}/pulse/{n}", r.id()),
                Task::Wind(Timer::Sucrose(i, n)),
            );
        }
    }
    fn absorb(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, at: Position) {
        if self.absorbed.is_some() || at.time >= self.until {
            return;
        }
        let targets = engine.targets();
        let color = if targets.iter().any(|t| t.hydro.amount > 0.) {
            Element::Hydro
        } else if targets.iter().any(|t| t.electro.amount > 0.) {
            Element::Electro
        } else if targets.iter().any(|t| t.cryo_affected()) {
            Element::Cryo
        } else {
            return;
        };
        self.absorbed = Some(color);
        let role = p.roots[self.token].role;
        self.bonus = Some(p.window(
            role,
            &format!("sucrose.absorbed/{color:?}"),
            after(at),
            self.until - at.time,
        ));
    }
    pub fn pulse(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize, at: Position, n: u64) {
        if i != self.token {
            return;
        }
        self.absorb(p, engine, at);
        let r = &p.roots[i];
        let snapshot = Position {
            time: r.at.time + Time::frames(47),
            root: r.at.root + 10,
            ..r.at
        };
        let mut emit = |index, element| {
            let mut h = Attack::new(
                r,
                format!("pulse/{n}/{element:?}"),
                Time::default(),
                index,
                "burst",
                element,
            )
            .attachment(app(1.0))
            .at(after(at));
            h.data.snapshot = Some(snapshot);
            p.hit(h);
        };
        emit(9, Element::Anemo);
        if let Some(color) = self.absorbed {
            emit(
                match color {
                    Element::Hydro => 11,
                    Element::Electro => 12,
                    _ => 13,
                },
                color,
            );
        }
    }
    pub fn event(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, e: &Event) {
        if e.hit_element().is_some() || matches!(e.kind, EventKind::Application { .. }) {
            self.absorb(p, engine, e.at);
        }
        let c = &p.rotation.characters[e.role];
        if c.name == "Sucrose"
            && c.talent1()
            && matches!(e.kind, EventKind::Special(SpecialKind::StellarSwirl { .. }))
        {
            p.window(e.role, "sucrose.a1/Cryo", after(e.at), Time::ms(8000));
        }
    }
    pub fn hit(&mut self, p: &mut Plan<'_>, h: &Attack) {
        let s = &h.data;
        let c = &p.rotation.characters[s.role];
        if c.talent1() {
            if let Some(selected) = p
                .rotation
                .selections
                .iter()
                .find(|r| r.action == s.action && r.part == s.part)
            {
                for reaction in &selected.reactions {
                    if let ManualReaction::Swirl(color) = reaction {
                        p.window(
                            s.role,
                            &format!("sucrose.a1/{color:?}"),
                            after(s.at),
                            Time::ms(8000),
                        );
                    }
                }
            }
        }
        if c.talent2() && matches!(&*s.category, "skill" | "burst") {
            let at = Position {
                step: s.at.step + 101,
                ..s.at
            };
            p.window(s.role, "sucrose.a4", at, Time::ms(8000));
        }
    }
}
