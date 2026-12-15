use super::{after, app, grouped, mode, model, Attack, Plan, Task, Timer};
use crate::rotation::Resource;
use crate::timeline::{Element, Engine, Position, Time};
use serde_json::json;

#[derive(Default)]
pub(super) struct Traveler {
    stars: usize,
    until: Time,
    frost: u8,
    freeze: u8,
    freeze_ready: Time,
    charge_ready: Time,
    coord: Time,
    shared: [Time; 4],
    upgraded: [bool; 4],
    c6: Option<usize>,
}

impl Traveler {
    fn glow(
        &mut self,
        p: &mut Plan<'_>,
        role: usize,
        action: &str,
        at: Position,
        amount: u8,
        reason: &str,
    ) {
        let old = self.frost;
        self.frost = amount.min(8);
        p.resources.push(Resource {
            at,
            role,
            action: action.into(),
            resource: "cryoTraveler.frostglow".into(),
            before: old.into(),
            after: self.frost.into(),
            reason: reason.into(),
            enabled: true,
        });
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        let t = r.at.time;
        match r.name() {
            "skill" => {
                self.stars = i;
                let count = if p.rotation.characters[r.role].constellation >= 4 {
                    5
                } else {
                    4
                };
                self.until = t + Time::ms(3000 * count);
                p.window(r.role, "traveler.star", after(r.at), Time::ms(3000 * count));
                p.hit(
                    Attack::new(r, "mist", Time::frames(19), 10, "skill", Element::Cryo)
                        .attachment(app(1.0)),
                );
                for n in 0..count {
                    for f in [197, 209] {
                        let at = Position {
                            time: t + Time::frames(180 * n + f),
                            root: r.at.root + 20,
                            ..r.at
                        };
                        p.schedule(
                            at,
                            format!("{}/crystal/{n}/{f}", r.id()),
                            Task::Glimmer(Timer::Crystal(i, n * 180 + f)),
                        );
                    }
                }
            }
            "burst" => {
                let at = Position {
                    time: t + Time::ms(600),
                    root: r.at.root + 10,
                    ..r.at
                };
                p.schedule(
                    at,
                    format!("{}/burst", r.id()),
                    Task::Glimmer(Timer::Javelin(i)),
                );
            }
            "charged" => {
                let special = self.freeze == 3 && t >= self.charge_ready;
                if special {
                    self.charge_ready = t + Time::ms(15000);
                    self.freeze = 0;
                }
                for (part, frame) in [10, 21].into_iter().enumerate() {
                    let at = Position {
                        time: t + Time::frames(frame),
                        root: r.at.root + 10,
                        ..r.at
                    };
                    p.schedule(
                        at,
                        format!("{}/charged/{part}", r.id()),
                        Task::Glimmer(Timer::Charged(i, part, special)),
                    );
                }
            }
            id => {
                let (category, index) = crate::rotation::freeze::normal(id, 6);
                p.hit(Attack::new(
                    r,
                    id,
                    r.offset,
                    index,
                    category,
                    Element::Physical,
                ));
            }
        }
    }
    pub fn crystal(&self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize, at: Position, f: u64) {
        if self.stars != i || engine.special.state().radiance {
            return;
        }
        p.hit(
            Attack::new(
                &p.roots[i],
                format!("crystal/{f}"),
                Time::default(),
                11,
                "skill",
                Element::Cryo,
            )
            .at(Position {
                root: at.root + 20,
                ..at
            })
            .attachment(app(1.0)),
        );
    }
    pub fn javelin(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize, at: Position) {
        let r = &p.roots[i];
        let count = self.frost;
        let full = count == 8;
        self.glow(p, r.role, r.id(), at, 0, "burst");
        if p.rotation.characters[r.role].constellation >= 6 {
            if let Some(k) = self.c6.filter(|&k| p.windows[k].covers(at)) {
                p.windows[k].close_after(at);
            }
            self.c6 = Some(p.window(
                r.role,
                &format!("traveler.c6/{count}"),
                after(at),
                Time::ms(15000),
            ));
        }
        let m = mode(engine);
        p.completions[i] = r.at.time + Time::ms(if full { 1398 } else { 1240 });
        for (n, ms) in [700, 1170, 1240, 1323, 1398]
            .into_iter()
            .take(if full { 5 } else { 3 })
            .enumerate()
        {
            let mut h = Attack::new(
                r,
                format!("javelin/{n}"),
                Time::ms(ms),
                12 + m,
                "burst",
                Element::Cryo,
            );
            h.data.at.root = at.root + 20;
            h.data.model = model(m);
            h.data.state = json!({"travelerGlow":count,"travelerRadiance":m});
            if m == 0 {
                h.application = Some(grouped("cryoTraveler.burst", 3, 2500));
            }
            p.hit(h);
        }
    }
    pub fn charged(
        &self,
        p: &mut Plan<'_>,
        engine: &Engine<'_>,
        i: usize,
        at: Position,
        part: usize,
        special: bool,
    ) {
        let mut h = Attack::new(
            &p.roots[i],
            format!("charged/{part}"),
            Time::default(),
            if special { 15 + part } else { 5 + part },
            "charged",
            if special {
                Element::Cryo
            } else {
                Element::Physical
            },
        )
        .at(Position {
            root: at.root + 20,
            ..at
        });
        if special {
            let m = mode(engine);
            h.data.model = model(m);
            h.data.state = json!({"travelerRadiance":m,"travelerFreezingIce":true});
            if m == 0 {
                h.application = Some(grouped("cryoTraveler.charged", 3, 2500));
            }
        }
        p.hit(h);
    }
    pub fn before(&self, p: &Plan<'_>, engine: &Engine<'_>, h: &mut Attack) {
        let s = &mut h.data;
        let name = &p.rotation.characters[s.role].name;
        let infused = s.index < 10 && s.at.time < self.until && engine.special.state().radiance;
        if infused {
            s.element = Element::Cryo;
            s.state["travelerRadiance"] = json!(1);
            if s.index != 7 {
                h.application = Some(grouped(
                    if s.category == "charged" {
                        "cryoTraveler.charged"
                    } else {
                        "cryoTraveler.normal"
                    },
                    3,
                    2500,
                ));
            }
        }
        s.params = json!({(name):{"cold_glow_stacks":s.state["travelerGlow"].as_u64().unwrap_or(0),
            "radiance_mode":s.state["travelerRadiance"].as_u64().unwrap_or(0),"c2_em_state":0}});
        s.config = json!({(name):{"e_infusion":infused}});
    }
    pub fn after(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &Attack) {
        let s = &h.data;
        let t = s.at.time;
        if s.index == 15 {
            self.glow(p, s.role, &s.action, s.at, self.frost + 2, "freezingIce");
        }
        if s.index == 11 {
            self.glow(p, s.role, &s.action, s.at, self.frost + 1, "crystal");
            if p.rotation.characters[s.role].constellation >= 2 {
                let front = engine.active;
                if t >= self.shared[front] {
                    self.upgraded[front] = false;
                }
                self.shared[front] = t + Time::ms(5000);
                p.window(
                    s.role,
                    &format!("traveler.share/{front}"),
                    after(s.at),
                    Time::ms(5000),
                );
                if self.upgraded[front] {
                    p.window(
                        s.role,
                        &format!("traveler.upgrade/{front}"),
                        after(s.at),
                        Time::ms(5000),
                    );
                }
            }
        }
        if matches!(&*s.category, "normal" | "charged" | "plunge")
            && t < self.until
            && t >= self.coord
            && engine.special.state().radiance
        {
            self.coord = t + Time::ms(200);
            let mut crystal = p
                .child(
                    s,
                    "coordination",
                    Time::default(),
                    s.role,
                    11,
                    "skill",
                    Element::Cryo,
                )
                .attachment(app(1.0));
            crystal.data.at.root += 20;
            p.hit(crystal);
        }
    }
    pub fn stellar(&mut self, p: &mut Plan<'_>, role: usize, owner: usize, at: Position) {
        if at.time >= self.freeze_ready {
            self.freeze_ready = at.time + Time::ms(2000);
            self.freeze = (self.freeze + 1).min(3);
        }
        if p.rotation.characters[role].constellation >= 2
            && at.time < self.shared[owner]
            && !self.upgraded[owner]
        {
            self.upgraded[owner] = true;
            p.window(
                role,
                &format!("traveler.upgrade/{owner}"),
                after(at),
                self.shared[owner] - at.time,
            );
        }
    }
}
