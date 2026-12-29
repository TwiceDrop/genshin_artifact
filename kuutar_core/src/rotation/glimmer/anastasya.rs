use super::{after, app, grouped, mode, model, Attack, Plan, Task, Timer};
use crate::timeline::{Element, Engine, Position, Time};
use serde_json::json;

pub(in crate::rotation) enum Tick {
    Crown,
    Burst(bool),
    Judgment(usize),
    Lance(usize),
}
#[derive(Default)]
pub(super) struct Anastasya {
    protection: u8,
    glory: Time,
    paused: Time,
    casting: bool,
    judgments: usize,
    crown: Time,
    token: usize,
    mercy: Time,
    seal: u8,
    seal_start: Time,
    seal_end: Time,
    seal_window: Option<usize>,
    returning: bool,
    encore: bool,
    c6: Time,
    ready: Time,
}

fn timer(p: &mut Plan<'_>, i: usize, at: Position, delay: Time, tick: Tick) {
    let next = Position {
        time: at.time + delay,
        root: at.root + 20,
        step: 0,
        ..at
    };
    p.schedule(
        next,
        format!("{}/anastasya", p.roots[i].id()),
        Task::Glimmer(Timer::Anastasya(i, tick)),
    );
}
fn attack(
    p: &Plan<'_>,
    i: usize,
    at: Position,
    index: usize,
    part: &str,
    protection: u8,
) -> Attack {
    let category = match index {
        0..=4 | 14..=23 => "normal",
        5 | 6 => "charged",
        7..=9 => "plunge",
        24 | 25 | 27 => "burst",
        _ => "skill",
    };
    let element = if index < 6 || (7..=9).contains(&index) {
        Element::Physical
    } else {
        Element::Cryo
    };
    let mut h =
        Attack::new(&p.roots[i], part, Time::default(), index, category, element).at(Position {
            root: at.root + 20,
            ..at
        });
    h.data.role = p.role("Anastasya").unwrap();
    h.data.state["anastasyaProtection"] = json!(protection);
    h
}
fn star(mut h: Attack, engine: &Engine<'_>) -> Attack {
    let mut m = mode(engine);
    if m == 0 && h.application.is_none() {
        m = 1;
    }
    h.data.state["anastasyaRadiance"] = json!(m);
    h.data.model = model(m);
    if m != 0 {
        h.application = None;
    }
    h
}
impl Anastasya {
    fn glory(&self, t: Time) -> bool {
        self.protection == 2 && (self.casting || t < self.glory)
    }
    fn seal(&mut self, p: &mut Plan<'_>, at: Position, role: usize, mode: u8, ms: u64) {
        self.seal = mode;
        self.seal_start = at.time;
        self.seal_end = at.time + Time::ms(ms);
        if let Some(k) = self.seal_window.filter(|&k| p.windows[k].covers(at)) {
            p.windows[k].close_after(at);
        }
        self.seal_window = Some(p.window(
            role,
            &format!("anastasya.seal/{mode}"),
            after(at),
            Time::ms(ms + 8000),
        ));
    }
    fn shorten(&mut self, p: &mut Plan<'_>, end: Time) {
        self.seal_end = self.seal_end.min(end);
        if let Some(k) = self.seal_window {
            p.windows[k].end = self.seal_end + Time::ms(8000);
        }
    }
    pub fn stellar(&mut self, p: &mut Plan<'_>, at: Position) {
        if self.seal == 1 && at.time >= self.seal_start {
            self.shorten(p, (self.seal_start + Time::ms(11000)).max(at.time));
        }
    }
    pub fn switch(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize, at: Position) {
        let Some(role) = p.role("Anastasya") else {
            return;
        };
        let from = engine.active;
        let to = p.roots[i].role;
        let t = at.time;
        if from == role && to != role {
            if t < self.mercy {
                self.seal(p, at, role, 1, 20000);
                self.returning = true;
            }
            if self.protection == 1 && self.encore && t < self.c6 {
                p.hit(star(attack(p, i, at, 32, "c6-return", 1), engine));
                self.encore = false;
            }
        } else if to == role && from != role && self.returning && t >= self.seal_end {
            p.hit(star(attack(p, i, at, 26, "return", 1), engine));
            self.returning = false;
        }
    }
    fn release(&mut self, p: &mut Plan<'_>, i: usize) -> bool {
        let at = p.roots[i].at;
        if !self.casting || self.judgments >= 3 || at.time < self.seal_end {
            return false;
        }
        let part = self.judgments;
        self.judgments += 1;
        self.encore = false;
        let delay = Time::ms([400, 600, 1900][part]);
        timer(p, i, at, delay, Tick::Judgment(part));
        if part == 2 {
            self.casting = false;
            self.glory = at.time + delay + self.paused;
        }
        p.completions[i] = at.time + delay;
        true
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize) {
        let r = &p.roots[i];
        let t = r.at.time;
        let glory = self.glory(t);
        if self.casting && t >= self.seal_end {
            self.encore = false;
        }
        match r.name() {
            "skill.release" => {
                self.release(p, i);
            }
            "skill" | "skill.hold" => {
                if r.name() == "skill" && self.release(p, i) {
                    return;
                }
                let hold = r.name() == "skill.hold";
                if !hold && glory && self.encore && t < self.c6 {
                    p.hit(star(attack(p, i, r.at, 33, "c6-hold", 2), engine));
                    self.encore = false;
                }
                self.protection = if hold { 2 } else { 1 };
                self.casting = false;
                self.glory = if hold {
                    t + Time::ms(15000)
                } else {
                    Time::default()
                };
                p.window(r.role, "anastasya.honor", after(r.at), Time::ms(20000));
                p.window(
                    r.role,
                    if hold {
                        "anastasya.hold"
                    } else {
                        "anastasya.tap"
                    },
                    after(r.at),
                    Time::ms(if hold { 15000 } else { 30000 }),
                );
                if p.rotation.characters[r.role].constellation >= 6 && t >= self.ready {
                    self.ready = t + Time::ms(15000);
                    self.c6 = t + Time::ms(30000);
                    self.encore = true;
                    p.window(r.role, "anastasya.c6", after(r.at), Time::ms(30000));
                }
                if hold {
                    self.crown = Time::default();
                } else {
                    self.token = i;
                    self.crown = t.max(self.mercy) + Time::ms(20000);
                    timer(p, i, r.at, Time::ms(1000), Tick::Crown);
                }
                p.hit(
                    attack(
                        p,
                        i,
                        r.at,
                        if hold { 11 } else { 10 },
                        "skill",
                        self.protection,
                    )
                    .attachment(app(1.0)),
                );
            }
            "burst" => {
                if glory {
                    self.paused = self.glory.max(t) - t;
                    self.casting = true;
                    self.seal(p, r.at, r.role, 2, 14000);
                    self.judgments = 0;
                } else {
                    if t < self.crown {
                        self.crown = self.crown + Time::ms(20000) - (self.mercy.max(t) - t);
                    }
                    self.mercy = t + Time::ms(20000);
                    p.window(r.role, "anastasya.mercy", after(r.at), Time::ms(20000));
                }
                timer(p, i, r.at, Time::ms(2000), Tick::Burst(glory));
            }
            id => {
                let (_, idx) = super::bow(id);
                let protection = if glory {
                    2
                } else {
                    u8::from(self.protection == 1)
                };
                if idx < 5 {
                    if glory {
                        timer(p, i, r.at, r.offset, Tick::Lance(idx));
                    } else {
                        for j in 0..[1, 1, 2, 3, 1][idx] {
                            p.hit(attack(p, i, r.at, idx, &format!("bow/{j}"), protection));
                        }
                    }
                } else if !glory || idx >= 7 {
                    let mut h = attack(p, i, r.at, idx, id, protection);
                    if idx == 6 {
                        h.application = Some(app(1.0));
                    }
                    p.hit(h);
                }
            }
        }
    }
    pub fn timer(
        &mut self,
        p: &mut Plan<'_>,
        engine: &Engine<'_>,
        i: usize,
        at: Position,
        tick: Tick,
    ) {
        match tick {
            Tick::Crown => {
                if self.token != i || at.time >= self.crown {
                    return;
                }
                let key = |part| {
                    format!(
                        "crown/{}/{part}",
                        at.time.ticks() - p.roots[i].at.time.ticks()
                    )
                };
                let application = || grouped("anastasya.crown", 3, 2500);
                p.hit(attack(p, i, at, 12, &key("ice"), 1).attachment(application()));
                p.hit(star(
                    attack(p, i, at, 13, &key("last"), 1).attachment(application()),
                    engine,
                ));
                if at.time < self.mercy {
                    p.hit(star(attack(p, i, at, 25, &key("mercy"), 1), engine));
                }
                timer(p, i, at, Time::ms(2000), Tick::Crown);
            }
            Tick::Burst(true) => p.hit(star(attack(p, i, at, 27, "glory", 2), engine)),
            Tick::Burst(false) => p.hit(attack(p, i, at, 24, "mercy", 1).attachment(app(1.0))),
            Tick::Judgment(n) => {
                if n == 0 {
                    for j in 0..5 {
                        let mut h = attack(p, i, at, 28, &format!("ice/{j}"), 2);
                        if j == 0 || j == 3 {
                            h.application = Some(app(1.0));
                        }
                        p.hit(h);
                    }
                }
                p.hit(star(attack(p, i, at, 29 + n, "stellar", 2), engine));
            }
            Tick::Lance(n) => {
                let application = || grouped("anastasya.lance", 2, 2500);
                for j in 0..[1, 2, 1, 3, 3][n] - 1 {
                    p.hit(
                        attack(p, i, at, 14 + n, &format!("ice/{j}"), 2).attachment(application()),
                    );
                }
                p.hit(star(
                    attack(p, i, at, 19 + n, "stellar", 2).attachment(application()),
                    engine,
                ));
                if self.seal == 2 && at.time < self.seal_end {
                    self.shorten(p, (self.seal_end - Time::ms(2000)).max(at.time));
                }
            }
        }
    }
    pub fn before(&self, p: &Plan<'_>, h: &mut Attack) {
        let s = &mut h.data;
        if p.role("Anastasya").is_none() {
            return;
        }
        s.state["honorProtection"] = json!(self.protection);
        if p.rotation.characters[s.role].name == "Anastasya" {
            s.params = json!({"Anastasya":{"protection":s.state["anastasyaProtection"],
                "radiance":s.state["anastasyaRadiance"].as_u64().unwrap_or(0),"cryo_honors":0,"non_cryo_honors":0,
                "burst_active":s.at.time<self.mercy,"c2_tap":p.covered("anastasya.tap",s.at),
                "c2_hold":p.covered("anastasya.hold",s.at),"c6_active":s.at.time<self.c6}});
        }
    }
}
