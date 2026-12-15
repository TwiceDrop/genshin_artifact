use super::{after, app, Attack, Plan, Task, Timer};
use crate::rotation::Resource;
use crate::special::SpecialKind;
use crate::timeline::{Element, Engine, Event, EventKind, Position, Time};
use serde_json::json;

#[derive(Default)]
pub(super) struct Faruzan {
    token: usize,
    manifest: Time,
    arrows: u8,
    guard: Time,
    next: Time,
}

impl Faruzan {
    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        let t = r.at.time;
        let old = self.arrows;
        let mut h = match r.name() {
            "skill" => {
                self.manifest = t + Time::ms(18200);
                self.arrows = if c.constellation >= 1 { 2 } else { 1 };
                Attack::new(r, "skill", r.offset, 9, "skill", Element::Anemo)
            }
            "burst" => {
                self.token = i;
                let duration = if c.constellation >= 2 { 1105 } else { 745 };
                let mut schedule = |frame, tick| {
                    let at = Position {
                        time: t + Time::frames(43 + frame),
                        root: r.at.root + 10,
                        ..r.at
                    };
                    p.schedule(at, format!("{}/burst/{frame}", r.id()), Task::Wind(tick));
                };
                schedule(0, Timer::Benefit(i, duration));
                for frame in (137..=duration).step_by(120) {
                    schedule(frame, Timer::Pulse(i));
                }
                Attack::new(r, "burst", r.offset, 11, "burst", Element::Anemo)
            }
            "charged" => {
                let hurricane = t < self.manifest && self.arrows > 0;
                if hurricane {
                    self.arrows -= 1;
                }
                let delay = r.offset - Time::frames(if c.talent1() && hurricane { 70 } else { 33 });
                p.completions[i] = t + delay;
                let mut h = Attack::new(r, "aim", delay, 5, "charged", Element::Anemo);
                h.data.state["hurricane"] = json!(hurricane);
                h
            }
            id => {
                let (category, index) = if id == "aimed" {
                    ("charged", 4)
                } else {
                    crate::rotation::freeze::normal(id, 5)
                };
                Attack::new(r, "attack", r.offset, index, category, Element::Physical)
            }
        };
        if h.data.element == Element::Anemo {
            h.application = Some(app(1.0));
        }
        if old != self.arrows {
            p.resources.push(Resource {
                at: r.at,
                role: r.role,
                action: r.id().into(),
                resource: "faruzan.arrows".into(),
                before: old.into(),
                after: self.arrows.into(),
                reason: r.name().into(),
                enabled: true,
            });
        }
        p.hit(h);
    }
    pub fn timer(&self, p: &mut Plan<'_>, i: usize, at: Position, duration: Option<u64>) {
        if i != self.token {
            return;
        }
        let role = p.roots[i].role;
        if let Some(frames) = duration {
            p.window(
                role,
                "faruzan.benefit",
                after(at),
                Time::frames(frames + 240),
            );
        } else {
            let ids: Vec<_> = (0..p.encounter.freezable.len()).collect();
            Self::shred(p, role, at, &ids);
        }
    }
    fn shred(p: &mut Plan<'_>, role: usize, at: Position, ids: &[usize]) {
        for target in ids {
            p.window(
                role,
                &format!("faruzan.shred/{target}"),
                after(at),
                Time::ms(4000),
            );
        }
    }
    pub fn before(&mut self, p: &Plan<'_>, h: &mut Attack) {
        let Some(role) = p.role("Faruzan") else {
            return;
        };
        let s = &mut h.data;
        if s.role == role {
            s.params = json!({"Faruzan":{"q_ratio":0}});
            s.config = json!({"Faruzan":{"talent2_ratio":0}});
        }
        if s.element == Element::Anemo
            && s.model.is_none()
            && matches!(
                s.category.as_str(),
                "normal" | "charged" | "plunge" | "skill" | "burst"
            )
            && p.rotation.characters[role].talent2()
            && s.at.time >= self.guard
            && p.covered("faruzan.benefit", s.at)
        {
            self.guard = s.at.time + Time::ms(800);
            s.state["faruzanGuard"] = json!(h.targets[0]);
        }
    }
    fn collapse(p: &mut Plan<'_>, h: &Attack, role: usize, kind: &str) {
        let mut child = p
            .child(
                &h.data,
                kind,
                Time::frames(33),
                role,
                10,
                "skill",
                Element::Anemo,
            )
            .attachment(app(1.0));
        child.data.snapshot = Some(after(h.data.at));
        p.follow(&h.data, child);
    }
    fn can_collapse(&mut self, p: &Plan<'_>, role: usize, at: Position) -> bool {
        if p.rotation.characters[role].constellation >= 6
            && at.time >= self.next
            && p.covered("faruzan.benefit", at)
        {
            self.next = at.time + Time::ms(3000);
            true
        } else {
            false
        }
    }
    pub fn hit(&mut self, p: &mut Plan<'_>, active: usize, h: &Attack) {
        let Some(role) = p.role("Faruzan") else {
            return;
        };
        let s = &h.data;
        if s.role == role {
            if s.index == 11 || s.index == 10 && p.rotation.characters[role].talent1() {
                Self::shred(p, role, s.at, &h.targets);
            }
            if s.state["hurricane"] == true {
                Self::collapse(p, h, role, "hurricane-collapse");
            }
        }
        if s.role == active && self.can_collapse(p, role, s.at) {
            Self::collapse(p, h, role, "c6-collapse");
        }
    }
    pub fn special(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, e: &Event) {
        let EventKind::Special(SpecialKind::Hit(ref impact)) = e.kind else {
            return;
        };
        let Some(role) = p.role("Faruzan") else {
            return;
        };
        if impact.contributors.contains(&engine.active) && self.can_collapse(p, role, e.at) {
            let root = p.roots.iter().find(|r| r.id() == e.action).unwrap();
            let at = Position {
                time: e.at.time + Time::frames(33),
                step: 0,
                ..e.at
            };
            let mut h = Attack::new(
                root,
                format!("{}/c6-collapse", e.id),
                Time::default(),
                10,
                "skill",
                Element::Anemo,
            )
            .attachment(app(1.0))
            .at(at);
            h.data.role = role;
            h.data.snapshot = Some(after(e.at));
            p.hit(h);
        }
    }
}
