use super::{app, Attack, Plan, Tag, Timer, DIRECT};
use crate::rotation::runtime::Task;
use crate::timeline::{Element, Position, Time};
use serde_json::json;

pub(super) fn seed(p: &mut Plan<'_>, index: usize) {
    let r = &p.roots[index];
    let cycle = r.name() == "skill.cycle";
    if r.is_cast("burst") {
        p.hit(
            Attack::new(r, "burst", Time::ms(2000), 13, "burst", Element::Hydro)
                .attachment(app(2.0)),
        );
        p.window(
            r.role,
            "月之领域",
            Position {
                time: r.at.time + Time::ms(2000),
                ..r.at
            },
            Time::ms(20000),
        );
    } else {
        p.hit(
            Attack::new(r, r.name(), Time::ms(400), 8, "skill", Element::Hydro)
                .attachment(app(1.0))
                .tag(Tag::Current { cycle, index }),
        );
        let prior = p.roots[..index]
            .iter()
            .rev()
            .find(|a| a.role == r.role && a.is_cast("skill"));
        if prior.is_some_and(|a| r.at.time < a.at.time + Time::ms(25000)) {
            return;
        }
        let mut end = r.at.time + Time::ms(25400);
        for next in p.roots[index + 1..]
            .iter()
            .filter(|a| a.role == r.role && a.is_cast("skill"))
        {
            if next.at.time + Time::ms(400) >= end {
                break;
            }
            end = next.at.time + Time::ms(25400);
        }
        let period = if p.rotation.characters[r.role].constellation >= 2 {
            4000
        } else {
            6000
        };
        for (index, interval) in [(9, 2000), (12, period)] {
            if index == 12 && !cycle {
                continue;
            }
            for n in 0.. {
                let delay = Time::ms(400 + interval * (n + 1));
                let t = r.at.time + delay;
                if t >= end || !p.inside(t) {
                    break;
                }
                let part = format!("{index}/{n}");
                p.hit(if index == 9 {
                    Attack::new(r, part, delay, index, "skill", Element::Hydro).attachment(app(1.0))
                } else {
                    Attack::new(r, part, delay, index, "skill", Element::Geo)
                        .model(DIRECT)
                        .tag(Tag::Gravity {
                            cycle: true,
                            c4: false,
                        })
                });
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Columbina {
    pub role: usize,
    constellation: u8,
    crystal_priority: bool,
    until: Time,
    charging_until: Time,
    c1: Time,
    c4: Time,
    cycle: bool,
    contacted: bool,
    gravity: u32,
    ticking: bool,
    source: usize,
    serial: usize,
}

impl Columbina {
    pub fn new(p: &Plan<'_>, role: usize) -> Self {
        let n = |el| p.encounter.actors.iter().filter(|&&e| e == el).count();
        Self {
            role,
            constellation: p.rotation.characters[role].constellation,
            crystal_priority: n(Element::Geo) > n(Element::Electro).max(n(Element::Dendro)),
            ..Self::default()
        }
    }
    pub fn before(&mut self, p: &mut Plan<'_>, h: &mut Attack) -> bool {
        if h.data.role != self.role {
            return true;
        }
        h.data.params = super::neutral("Columbina", &p.encounter.actors);
        if let Tag::Gravity { cycle, c4 } = h.tag {
            if cycle && !self.contacted {
                return false;
            }
            let c4 = if cycle { self.grant(p, h.data.at) } else { c4 };
            h.data.state["columbinaC4"] = json!(c4);
        }
        true
    }
    fn grant(&mut self, p: &mut Plan<'_>, at: Position) -> bool {
        if self.constellation >= 1 {
            p.window(
                self.role,
                "引力干涉·护盾",
                Position {
                    step: at.step + 1,
                    ..at
                },
                Time::ms(8000),
            );
        }
        let c4 = self.constellation >= 4 && at.time >= self.c4;
        if c4 {
            self.c4 = at.time + Time::ms(15000);
        }
        c4
    }
    fn gravity_hit(&mut self, p: &mut Plan<'_>, at: Position) {
        let c4 = self.grant(p, at);
        let impact = Position {
            time: at.time + Time::frames(43),
            step: at.step + 1,
            ..at
        };
        let part = format!("gravity/{}", self.serial);
        self.serial += 1;
        p.hit(
            Attack::new(
                &p.roots[self.source],
                part,
                Time::default(),
                12,
                "skill",
                Element::Geo,
            )
            .model(DIRECT)
            .at(impact)
            .tag(Tag::Gravity { cycle: false, c4 }),
        );
    }
    pub fn hit(&mut self, p: &mut Plan<'_>, h: &Attack) {
        let at = h.data.at;
        if let Tag::Current { cycle, index } = h.tag {
            if at.time >= self.until {
                self.source = index;
                self.cycle = cycle;
                self.contacted = false;
                self.gravity = 0;
                self.charging_until = Time::default();
                self.ticking = false;
                self.serial = 0;
            }
            self.until = at.time + Time::ms(25000);
            if !self.cycle && self.constellation >= 1 && self.crystal_priority && at.time >= self.c1
            {
                self.gravity_hit(p, at);
                self.c1 = at.time + Time::ms(15000);
            }
        }
        if h.data.role == self.role && h.data.index == 12 {
            let after = Position {
                step: at.step + 1,
                ..at
            };
            if p.rotation.characters[self.role].talent1() {
                p.window(self.role, "月诱", after, Time::ms(10000));
            }
            if self.constellation >= 2 {
                p.window(self.role, "哥伦比娅·二命", after, Time::ms(8000));
            }
        }
        if h.data.model.as_deref() == Some(DIRECT) {
            self.charge(p, at);
        }
    }
    pub fn charge(&mut self, p: &mut Plan<'_>, at: Position) {
        if at.time >= self.until {
            return;
        }
        if self.cycle {
            self.contacted = true;
            return;
        }
        self.charging_until = at.time + Time::ms(2000);
        if !self.ticking {
            self.ticking = true;
            self.schedule(p, at, Time::default());
        }
    }
    fn schedule(&self, p: &mut Plan<'_>, at: Position, delay: Time) {
        let at = Position {
            step: at.step + 1,
            time: at.time + delay,
            ..at
        };
        p.schedule(
            at,
            format!("columbina/{}/gravity", self.source),
            Task::Timer(Timer::Gravity(self.source)),
        );
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, at: Position, index: usize) {
        if index != self.source {
            return;
        }
        if at.time >= self.until || at.time >= self.charging_until {
            self.ticking = false;
            return;
        }
        self.gravity += if self.constellation >= 2 { 67 } else { 50 };
        if self.gravity >= 6000 {
            self.gravity = 0;
            self.gravity_hit(p, at);
        }
        self.schedule(p, at, Time::ms(50));
    }
    pub fn reaction(&mut self, p: &mut Plan<'_>, at: Position) {
        self.charge(p, at);
        if self.constellation == 6 && p.covered("月之领域", at) {
            p.window(
                self.role,
                "哥伦比娅·六命",
                Position {
                    step: at.step + 1,
                    ..at
                },
                Time::ms(8000),
            );
        }
    }
}
