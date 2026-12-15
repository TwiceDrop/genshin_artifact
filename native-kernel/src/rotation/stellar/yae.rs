use super::{app, grouped, Attack, Plan, Task, Timer, CONDUCT};
use crate::timeline::{Element, Engine, Position, Time};
use serde_json::json;

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    match r.name() {
        "skill" => p.completions[i] = r.at.time + Time::frames(34),
        "burst" => p.hit(
            Attack::new(r, "burst", Time::frames(100), 11, "burst", Element::Electro)
                .attachment(app(1.0)),
        ),
        id => {
            let (category, index) = crate::rotation::freeze::normal(id, 3);
            let delay = [24, 32, 43, 90, 0, 0, 0][index];
            let mut h = Attack::new(
                r,
                id,
                Time::frames(delay),
                index,
                category,
                Element::Electro,
            );
            if index != 4 {
                h.application = Some(if index < 3 {
                    grouped("yae.normal", 3, 2500)
                } else {
                    app(1.0)
                });
            }
            p.hit(h);
        }
    }
}

#[derive(Default)]
pub(super) struct Yae {
    totems: Vec<(usize, Time, usize)>,
    enhanced: Time,
    ready: Time,
}

impl Yae {
    fn count(&self, t: Time) -> usize {
        self.totems
            .iter()
            .filter(|(_, until, _)| t < *until)
            .count()
    }
    fn rank(&self, p: &Plan<'_>, t: Time) -> usize {
        let Some(role) = p.role("YaeMiko") else {
            return 0;
        };
        let count = self.count(t);
        count + usize::from(count > 0 && p.rotation.characters[role].constellation >= 2)
    }
    pub fn reaction(&mut self, p: &mut Plan<'_>, at: Position, role: usize) {
        self.enhanced = at.time + Time::ms(8000);
        let c = &p.rotation.characters[role];
        if c.name == "YaeMiko" && c.constellation >= 1 {
            p.window(role, "yae.c1", super::after(at), Time::ms(10000));
        }
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        if r.is_cast("skill") {
            let at = Position {
                time: r.at.time + Time::frames(34),
                root: r.at.root + 10,
                order: 0,
                step: 0,
            };
            p.schedule(
                at,
                format!("{}/spawn", r.id()),
                Task::Stellar(Timer::Sakura(i, None)),
            );
        } else if r.is_cast("burst") {
            let count = self.count(r.at.time);
            p.completions[i] = r.at.time + Time::frames([100, 154, 178, 202][count]);
            for n in 0..count {
                let at = Position {
                    time: r.at.time + Time::frames(154 + n as u64 * 24),
                    ..r.at
                };
                p.hit(
                    Attack::new(
                        r,
                        format!("thunder/{n}"),
                        Time::default(),
                        12,
                        "burst",
                        Element::Electro,
                    )
                    .at(at)
                    .attachment(app(1.0)),
                );
            }
        }
    }
    pub fn timer(
        &mut self,
        p: &mut Plan<'_>,
        engine: &Engine<'_>,
        i: usize,
        at: Position,
        shot: Option<usize>,
    ) {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        let (next, n) = if let Some(n) = shot {
            if !self
                .totems
                .iter()
                .any(|&(owner, until, _)| owner == i && at.time < until)
            {
                return;
            }
            let rank = self.rank(p, at.time);
            let enhanced = at.time < self.enhanced && at.time >= self.ready;
            let star = enhanced && engine.special.state().radiance;
            if enhanced {
                self.enhanced = Time::default();
                self.ready = at.time + Time::ms(2500);
            }
            let mut h = Attack::new(
                r,
                format!("sakura/{n}"),
                Time::default(),
                6 + rank,
                "skill",
                Element::Electro,
            )
            .at(Position {
                time: at.time + Time::frames(1),
                ..at
            })
            .attachment(grouped("yae.sakura", 3, 2500));
            h.data.state = json!({"yaeEnhanced":enhanced,"yaeStellar":star,"yaeSakura":r.id()});
            p.hit(h);
            (at.time + Time::frames(176), n + 1)
        } else {
            self.totems.retain(|&(_, end, _)| end > at.time);
            if self.totems.len() >= 3 {
                let (_, _, window) = self.totems.remove(0);
                p.windows[window].close_after(at);
                if c.talent1() {
                    let star = engine.special.state().radiance;
                    let impact = Position {
                        time: at.time + Time::frames(64),
                        ..at
                    };
                    let mut h = Attack::new(
                        r,
                        "replacement",
                        Time::default(),
                        if star { 14 } else { 13 },
                        if star { "skill" } else { "other" },
                        Element::Electro,
                    )
                    .at(impact);
                    if star {
                        h = h.model(CONDUCT);
                    }
                    p.completions[i] = impact.time;
                    p.hit(h);
                }
            }
            let window = p.window(r.role, "yae.sakura", super::after(at), Time::ms(24000));
            self.totems.push((i, at.time + Time::ms(24000), window));
            (r.at.time + Time::ms(2000), 0)
        };
        if next < r.at.time + Time::frames(34) + Time::ms(24000) {
            p.schedule(
                Position { time: next, ..at },
                format!("{}/shot/{n}", r.id()),
                Task::Stellar(Timer::Sakura(i, Some(n))),
            );
        }
    }
    pub fn prepare(&self, h: &mut Attack) {
        h.data.params = json!({"YaeMiko":{"stellar_conduct_state":false,"sakura_level":0}});
        h.data.config = json!({"YaeMiko":{"c4_q_buff":false}});
    }
    pub fn after(&mut self, p: &mut Plan<'_>, h: &Attack) {
        let s = &h.data;
        let c = &p.rotation.characters[s.role];
        if s.model.as_deref() == Some(CONDUCT) && c.constellation >= 1 {
            p.window(s.role, "yae.c1", super::after(s.at), Time::ms(10000));
        }
        if s.state.get("yaeSakura").is_some() {
            if c.constellation >= 4 {
                p.window(s.role, "yae.c4", super::after(s.at), Time::ms(5000));
            }
            if s.state["yaeStellar"] == true {
                let mut h = p
                    .child(
                        s,
                        "enhanced-star",
                        Time::ms(200),
                        s.role,
                        16,
                        "skill",
                        Element::Electro,
                    )
                    .model(CONDUCT);
                h.targets = vec![s.targets[0]];
                p.hit(h);
            }
        }
    }
}
