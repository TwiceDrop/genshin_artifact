use super::{app, grouped, Attack, Plan, Task, Timer, CONDUCT};
use crate::rotation::{Heal, Resource};
use crate::timeline::{Element, Engine, Position, Time};
use serde_json::json;
use std::collections::HashSet;

pub(super) fn basic(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    let id = r.name();
    let name = &*p.rotation.characters[r.role].name;
    let category = if id.starts_with("normal.") {
        "normal"
    } else if id.starts_with("plunge") {
        "plunge"
    } else {
        "charged"
    };
    let indexes: &[usize] = match (name, id) {
        (_, "normal.1") => &[0],
        (_, "normal.2") => &[1],
        ("Sandrone", "normal.3") => &[2],
        (_, "normal.3") => &[2, 3],
        ("Qiqi", "normal.4") => &[4, 5],
        (_, "normal.4") => &[4],
        ("Qiqi", "normal.5") => &[6],
        (_, "normal.5") => &[5],
        ("Qiqi", "charged") => &[7, 8],
        ("Odette", "charged") => &[6],
        ("Alyosha", "charged") => &[5],
        ("Qiqi", "plunge.collision") => &[9],
        ("Qiqi", "plunge.low") => &[10],
        ("Qiqi", "plunge") => &[11],
        ("Alyosha", "plunge.collision") => &[6],
        ("Alyosha", "plunge.low") => &[7],
        ("Alyosha", "plunge") => &[8],
        (_, "plunge.collision") => &[7],
        (_, "plunge.low") => &[8],
        (_, "plunge") => &[9],
        _ => unreachable!(),
    };
    for (part, &index) in indexes.iter().enumerate() {
        p.hit(Attack::new(
            r,
            format!("{id}/{part}"),
            Time::ms(50 * part as u64),
            index,
            category,
            Element::Physical,
        ));
    }
}

pub(super) fn alyosha(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    if r.is_cast("skill") {
        let hold = r.name() == "skill.hold";
        p.hit(
            Attack::new(
                r,
                "skill",
                Time::frames(if hold { 113 } else { 18 }),
                if hold { 10 } else { 9 },
                "skill",
                Element::Electro,
            )
            .attachment(app(1.0)),
        );
    } else if r.is_cast("burst") {
        let life = r.at.time
            + Time::ms(if p.rotation.characters[r.role].constellation >= 2 {
                20000
            } else {
                14000
            });
        let end = p.recast(i, "burst").map_or(life, |a| a.time.min(life));
        for n in 0.. {
            let offset = Time::frames(79 + n * 118);
            if r.at.time + offset >= end {
                break;
            }
            for (name, index, delay) in [
                ("field", 11, offset),
                ("tugarin", 12, offset + Time::frames(39)),
            ] {
                if r.at.time + delay < end {
                    p.hit(
                        Attack::new(
                            r,
                            format!("{name}/{n}"),
                            delay,
                            index,
                            "burst",
                            Element::Electro,
                        )
                        .attachment(grouped("alyosha.burst", 2, 1600)),
                    );
                }
            }
        }
    } else {
        basic(p, i);
    }
}

fn qiqi_app() -> crate::timeline::Application {
    grouped("qiqi.elementalArt", 2, 2000)
}
pub(super) fn qiqi(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    if r.is_cast("skill") {
        let life = r.at.time + Time::ms(15000);
        let end = p.recast(i, "skill").map_or(life, |a| a.time.min(life));
        p.hit(
            Attack::new(r, "initial", Time::frames(32), 12, "skill", Element::Cryo)
                .attachment(qiqi_app()),
        );
        let snapshot = Position {
            time: r.at.time + Time::frames(32),
            root: r.at.root + 19,
            order: 0,
            step: 0,
        };
        for n in 0.. {
            let delay = Time::ms(1600 + (n + 1) / 2 * 2250 + n / 2 * 1000);
            if r.at.time + delay >= end {
                break;
            }
            let mut h = Attack::new(r, format!("ring/{n}"), delay, 15, "skill", Element::Cryo)
                .attachment(qiqi_app());
            h.data.snapshot = Some(snapshot);
            p.hit(h);
        }
        for n in 0.. {
            let time = snapshot.time + Time::ms(n * 4500);
            if time >= end {
                break;
            }
            p.schedule(
                Position {
                    time,
                    root: r.at.root + 30,
                    ..r.at
                },
                format!("{}/periodic/{n}", r.id()),
                Task::Heal(i, "qiqi.periodic", false),
            );
        }
    } else if r.is_cast("burst") {
        p.hit(
            Attack::new(r, "burst", Time::frames(82), 17, "burst", Element::Cryo)
                .attachment(app(2.0)),
        );
    } else {
        basic(p, i);
    }
}

#[derive(Default)]
pub(super) struct Support {
    herald: Time,
    coordinated: [Time; 4],
    empowered: HashSet<String>,
    qiqi_uses: usize,
    marks: Vec<Time>,
    precision: usize,
    until: Time,
}

impl Support {
    pub fn cast(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize) {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        if c.name != "Qiqi" {
            return;
        }
        if r.name() == "skill" {
            self.herald = r.at.time + Time::ms(15000);
            p.window(r.role, "qiqi.herald", super::after(r.at), Time::ms(15000));
        } else if r.name() == "burst" {
            if engine.special.state().radiance {
                self.empowered.insert(r.id().into());
            }
            if c.constellation >= 6 {
                self.qiqi_uses = 4;
                p.window(r.role, "qiqi.c6", super::after(r.at), Time::ms(12000));
            }
        }
    }
    pub fn prepare(&mut self, p: &Plan<'_>, active: usize, h: &mut Attack) {
        let s = &mut h.data;
        let name = &*p.rotation.characters[s.role].name;
        if name == "Qiqi" {
            s.params = json!({"Qiqi":{"stellar_conduct_state":false}});
        }
        if name == "Alyosha" {
            s.params =
                json!({"Alyosha":{"hunter_precision_stacks":0,"stellar_conduct_state":false}});
        }
        if self.qiqi_uses > 0
            && name != "Qiqi"
            && active == s.role
            && s.model.as_deref() == Some(CONDUCT)
            && p.covered("qiqi.c6", s.at)
        {
            self.qiqi_uses -= 1;
            s.state["qiqiC6"] = json!(true);
        }
    }
    pub fn marks(
        &mut self,
        p: &mut Plan<'_>,
        at: Position,
        role: usize,
        action: String,
        targets: Vec<usize>,
        apply: bool,
    ) {
        let c = &p.rotation.characters[role];
        if self.until <= at.time {
            self.precision = 0;
        }
        let before = self.precision;
        for id in targets {
            if self.marks[id] > at.time {
                self.marks[id] = Time::default();
                self.precision = (self.precision + 1).min(if c.constellation >= 6 { 2 } else { 1 });
                self.until = at.time + Time::ms(15000);
                p.window(role, "alyosha.precision", super::after(at), Time::ms(15000));
            } else if apply {
                self.marks[id] = at.time + Time::ms(15000);
            }
        }
        p.resources.push(Resource {
            role,
            at: super::after(at),
            action,
            resource: "alyosha.precision".into(),
            reason: "猎者之准".into(),
            before: before as f64,
            after: self.precision as f64,
            enabled: true,
        });
    }
    pub fn after(&mut self, p: &mut Plan<'_>, active: usize, h: &Attack) {
        let s = &h.data;
        let c = &p.rotation.characters[s.role];
        if c.name == "Alyosha" && matches!(s.index, 4 | 9..=12) {
            self.marks
                .resize(p.encounter.freezable.len(), Time::default());
            if s.index == 11 && c.constellation >= 2 {
                self.marks[h.targets[0]] = s.at.time + Time::ms(15000);
            }
            if s.index != 11 {
                let at = Position {
                    time: s.at.time + Time::ms(100),
                    step: 0,
                    ..s.at
                };
                p.schedule(
                    at,
                    format!("{}/{}/mark", s.action, s.part),
                    Task::Stellar(Timer::Mark(
                        s.role,
                        s.action.clone(),
                        h.targets.clone(),
                        s.index != 12,
                    )),
                );
            }
            if s.index == 12 {
                if c.talent1() {
                    p.heals.push(Heal {
                        at: super::after(s.at),
                        role: s.role,
                        action: s.action.clone(),
                        healing: "alyosha.a1".into(),
                        recipients: vec![active],
                    });
                }
                if c.constellation >= 4 {
                    p.heals.push(Heal {
                        at: super::after(super::after(s.at)),
                        role: s.role,
                        action: s.action.clone(),
                        healing: "alyosha.c4".into(),
                        recipients: vec![0, 1, 2, 3],
                    });
                }
            }
        }
        let Some(q) = p.role("Qiqi") else { return };
        if s.role == q && s.index == 17 && self.empowered.contains(&s.action) {
            p.hit(
                p.child(
                    s,
                    "burst-star",
                    Time::default(),
                    q,
                    19,
                    "burst",
                    Element::Cryo,
                )
                .model(CONDUCT),
            );
        }
        if s.role == active
            && !(s.role == q && s.index == 16)
            && s.at.time < self.herald
            && s.at.time >= self.coordinated[s.role]
        {
            self.coordinated[s.role] = s.at.time + Time::ms(2200);
            let hit = p
                .child(
                    s,
                    "coordinate",
                    Time::frames(1),
                    q,
                    16,
                    "skill",
                    Element::Cryo,
                )
                .attachment(qiqi_app());
            p.follow(s, hit);
        }
    }
}
