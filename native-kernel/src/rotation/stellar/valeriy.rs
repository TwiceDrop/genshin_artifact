use super::{after, app, grouped, Attack, Plan, Task, Timer, CONDUCT};
use crate::rotation::Resource;
use crate::timeline::{Element, Engine, Position, Time};
use serde_json::json;

#[derive(Default)]
pub(super) struct Valeriy {
    cast: bool,
    momentum: f64,
    gained: f64,
    burst_until: Time,
    convert_until: Time,
    token: usize,
    used: f64,
    remaining: usize,
    directive: Time,
}
impl Valeriy {
    fn change(
        &mut self,
        p: &mut Plan<'_>,
        role: usize,
        at: Position,
        action: &str,
        amount: Option<f64>,
    ) {
        let before = self.momentum;
        let limit = if p.rotation.characters[role].constellation >= 4 {
            130.0
        } else {
            100.0
        };
        self.momentum = amount.map_or(0., |extra| (before + extra).min(limit));
        p.resources.push(Resource {
            at,
            role,
            action: action.into(),
            resource: "valeriy.momentum".into(),
            before,
            after: self.momentum,
            reason: if amount.is_some() {
                "gain".into()
            } else {
                "mortar".into()
            },
            enabled: true,
        });
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        let t = r.at.time;
        match r.name() {
            "skill" => {
                let gain = if !self.cast && c.constellation >= 1 {
                    100.0
                } else {
                    40.0
                };
                self.change(
                    p,
                    r.role,
                    r.at,
                    r.id(),
                    Some(gain * if c.constellation >= 4 { 1.3 } else { 1.0 }),
                );
                self.cast = true;
                self.convert_until = t + Time::ms(800);
                p.window(r.role, "valeriy.shield", after(r.at), Time::ms(18000));
                if c.constellation >= 2 {
                    p.window(r.role, "valeriy.c2", after(r.at), Time::ms(18000));
                }
                p.hit(
                    Attack::new(r, "skill", Time::ms(500), 8, "skill", Element::Electro)
                        .attachment(app(1.0)),
                );
            }
            "burst" => {
                self.convert_until = t + Time::ms(800);
                self.burst_until = t + Time::ms(13100);
                self.gained = 0.;
                self.token = i;
                p.hit(
                    Attack::new(r, "burst", Time::ms(1100), 10, "burst", Element::Electro)
                        .attachment(app(1.0)),
                );
                for n in 0..12 {
                    let at = Position {
                        time: t + Time::ms(1100 + 1000 * n),
                        root: r.at.root + 30,
                        order: 0,
                        step: 0,
                    };
                    p.schedule(
                        at,
                        format!("{}/barrage/{n}", r.id()),
                        Task::Stellar(Timer::Barrage(i, n)),
                    );
                }
            }
            id if id.starts_with("plunge") => {
                let index = match id {
                    "plunge.collision" => 5,
                    "plunge.low" => 6,
                    _ => 7,
                };
                p.hit(Attack::new(
                    r,
                    id,
                    Time::default(),
                    index,
                    "plunge",
                    Element::Physical,
                ));
            }
            id => {
                if self.momentum >= 40.0 && (id == "charged" || t < self.convert_until) {
                    let mut h =
                        Attack::new(r, "mortar", Time::ms(500), 4, "charged", Element::Electro)
                            .attachment(app(1.0));
                    h.data.state["valeriyGrant"] = json!(self.momentum);
                    self.change(p, r.role, r.at, r.id(), None);
                    p.hit(h);
                } else {
                    let (category, index) = crate::rotation::freeze::normal(id, 3);
                    let at = Position {
                        step: 1,
                        root: r.at.root + 20,
                        ..r.at
                    };
                    p.hit(
                        Attack::new(
                            r,
                            "ordinary",
                            Time::default(),
                            index,
                            category,
                            Element::Physical,
                        )
                        .at(at),
                    );
                    p.completions[i] = t;
                }
            }
        }
    }
    pub fn barrage(&mut self, p: &mut Plan<'_>, i: usize, n: u64, at: Position) {
        if i != self.token {
            return;
        }
        p.hit(
            Attack::new(
                &p.roots[i],
                format!("barrage/{n}"),
                Time::default(),
                11,
                "burst",
                Element::Electro,
            )
            .at(Position {
                root: at.root + 20,
                step: 1,
                ..at
            })
            .attachment(grouped("valeriy.barrage", 2, 2000)),
        );
    }
    fn eligible(active: usize, h: &Attack) -> bool {
        h.data.role == active
            && h.data.element == Element::Electro
            && matches!(
                &*h.data.category,
                "normal" | "charged" | "plunge" | "skill" | "burst"
            )
    }
    pub fn before(&mut self, p: &Plan<'_>, engine: &Engine<'_>, h: &mut Attack) {
        if p.rotation.characters[h.data.role].name == "Valeriy" {
            h.data.params = json!({"Valeriy":{"radiance":false,"directive":false,"momentum":0,"shield_overflow":0,
                "c2_active":false,"c6_active":false,"on_field":false}});
        }
        if !Self::eligible(engine.active, h) || h.data.at.time >= self.directive {
            return;
        }
        let star = h.data.model.as_deref() == Some(CONDUCT);
        if engine.special.state().radiance != star {
            return;
        }
        let used = self.remaining.min(h.targets.len());
        self.remaining -= used;
        h.data.state["valeriyUsed"] = json!(used);
        h.data.state["valeriyMomentum"] = json!(self.used);
    }
    pub fn after(&mut self, p: &mut Plan<'_>, active: usize, h: &Attack) {
        let Some(role) = p.role("Valeriy") else {
            return;
        };
        let c = &p.rotation.characters[role];
        let s = &h.data;
        if s.role != role
            && c.talent1()
            && Self::eligible(active, h)
            && s.at.time < self.burst_until
        {
            let (limit, amount): (f64, f64) = if c.constellation >= 4 {
                (104., 6.5)
            } else {
                (80., 5.)
            };
            let gain = amount.min(limit - self.gained);
            self.change(p, role, s.at, &s.action, Some(gain));
            self.gained += gain;
        }
        if s.role != role {
            return;
        }
        if c.constellation >= 6 && matches!(s.index, 4 | 11) {
            p.window(role, "valeriy.c6", after(s.at), Time::ms(7000));
        }
        if let Some(grant) = s.state["valeriyGrant"].as_f64() {
            self.remaining = 15;
            self.used = grant;
            self.directive = s.at.time + Time::ms(18000);
            p.window(role, "valeriy.directive", after(s.at), Time::ms(18000));
        }
    }
}
