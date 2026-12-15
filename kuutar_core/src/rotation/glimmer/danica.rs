use super::{after, app, grouped, Attack, Plan, Task, Timer};
use crate::rotation::{EnergyGrant, Resource};
use crate::timeline::{Element, Engine, Position, Time};
use serde_json::json;

#[derive(Default)]
pub(super) struct Danica {
    anchor: Time,
    coord: Time,
    heart_ready: Time,
    guard_ready: Time,
    c2: Time,
    order: Time,
    own_energy: Time,
    team_energy: Time,
    shield: Option<usize>,
    anchor_window: Option<usize>,
    form_window: Option<usize>,
    burst: Option<usize>,
    form: u8,
    heart: u8,
    cleaning: u8,
    skip: usize,
    cleans: u8,
    odes: [u8; 4],
}
fn close(p: &mut Plan<'_>, window: &mut Option<usize>, at: Position) {
    if let Some(w) = window.take().filter(|&w| p.windows[w].covers(at)) {
        p.windows[w].close_after(at);
    }
}
fn grant(p: &mut Plan<'_>, role: usize, at: Position, action: &str, amount: f64, reason: &str) {
    p.energy.push(EnergyGrant {
        at: after(at),
        role,
        action: action.to_owned(),
        amount,
        reason: reason.into(),
    });
}
fn direct(h: Attack) -> Attack {
    h.model("direct.stellarConduct")
}
impl Danica {
    fn form(&mut self, p: &mut Plan<'_>, role: usize, at: Position, form: u8) {
        close(p, &mut self.form_window, at);
        self.form = form;
        if form != 0 {
            self.form_window = Some(p.window(
                role,
                &format!("danica.form/{form}"),
                after(at),
                self.anchor - at.time,
            ));
        }
    }
    fn change(
        &mut self,
        p: &mut Plan<'_>,
        role: usize,
        at: Position,
        action: &str,
        n: u8,
        reason: &str,
    ) {
        let old = self.heart;
        self.heart = n.min(100);
        p.resources.push(Resource {
            at,
            role,
            action: action.into(),
            resource: "danica.heart".into(),
            before: old.into(),
            after: self.heart.into(),
            reason: reason.into(),
            enabled: true,
        });
    }
    fn energy(&mut self, p: &mut Plan<'_>, role: usize, at: Position, action: &str) {
        if at.time >= self.own_energy && p.rotation.characters[role].constellation >= 1 {
            self.own_energy = at.time + Time::ms(14000);
            grant(p, role, at, action, 20., "danica.special");
        }
    }
    fn place(&mut self, p: &mut Plan<'_>, role: usize, at: Position) {
        self.anchor = at.time + Time::ms(25000);
        if p.rotation.characters[role].constellation >= 2 {
            self.odes = [10; 4];
        }
        close(p, &mut self.burst, at);
        close(p, &mut self.anchor_window, at);
        self.anchor_window = Some(p.window(role, "danica.anchor", after(at), Time::ms(25000)));
    }
    pub fn switch(&mut self, p: &mut Plan<'_>, from: usize, i: usize, at: Position) {
        let Some(role) = p.role("Danica") else {
            return;
        };
        let r = &p.roots[i];
        let t = at.time;
        if from == role && r.role != role {
            self.order = Time::default();
            if self.form == 2 {
                close(p, &mut self.shield, at);
            }
        } else if r.role == role && from != role && t >= self.guard_ready {
            let opening =
                t >= self.anchor && t >= self.c2 && p.rotation.characters[role].constellation >= 2;
            if opening || t < self.anchor && self.heart >= 100 && self.form != 2 {
                self.guard_ready = t + Time::ms(16500);
                if opening {
                    self.c2 = t + Time::ms(25500);
                }
                self.change(p, role, at, r.id(), 0, "guard");
                let due = Position {
                    time: t + Time::ms(500),
                    root: at.root + 20,
                    ..at
                };
                p.schedule(
                    due,
                    format!("{}/guard", r.id()),
                    Task::Glimmer(Timer::Guard(i, opening)),
                );
            }
        }
    }
    pub fn guard(&mut self, p: &mut Plan<'_>, i: usize, at: Position, opening: bool) {
        let r = &p.roots[i];
        self.energy(p, r.role, at, r.id());
        self.place(p, r.role, at);
        self.form(p, r.role, at, 1);
        close(p, &mut self.shield, at);
        self.shield = Some(p.window(r.role, "danica.shield", after(at), self.anchor - at.time));
        if opening {
            self.order = at.time + Time::ms(6000);
        }
        let mut h = direct(
            Attack::new(r, "guard", Time::default(), 10, "skill", Element::Electro).at(Position {
                root: at.root + 20,
                ..at
            }),
        );
        h.data.state["danicaForm"] = json!(1);
        p.hit(h);
    }
    fn clean(&mut self, p: &mut Plan<'_>, i: usize, order: bool) {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        self.energy(p, r.role, r.at, r.id());
        self.change(p, r.role, r.at, r.id(), 0, "clean");
        if self.form != 2 {
            close(p, &mut self.burst, r.at);
        }
        self.form(p, r.role, r.at, 2);
        self.cleans += 1;
        self.skip = (self.skip + 1).min(3);
        if c.talent2() {
            self.cleaning = (self.cleaning + 1).min(3);
        }
        if order {
            self.odes = [10; 4];
            self.order = Time::default();
        }
        close(p, &mut self.shield, r.at);
        if c.constellation >= 4 {
            self.shield = Some(p.window(
                r.role,
                "danica.shield",
                after(r.at),
                self.anchor - r.at.time,
            ));
        }
        let mut h = direct(Attack::new(
            r,
            "clean",
            Time::default(),
            if order { 23 } else { 11 },
            "skill",
            Element::Electro,
        ));
        h.data.state["danicaForm"] = json!(2);
        p.hit(h);
        if self.cleans >= 5 {
            let at = Position {
                time: r.at.time + Time::ms(1),
                root: r.at.root + 20,
                ..r.at
            };
            p.schedule(
                at,
                format!("{}/finish", r.id()),
                Task::Glimmer(Timer::Finish(i)),
            );
        }
    }
    pub fn finish(&mut self, p: &mut Plan<'_>, i: usize, at: Position) {
        self.anchor = Time::default();
        self.form(p, p.roots[i].role, at, 0);
        close(p, &mut self.shield, at);
        close(p, &mut self.burst, at);
        close(p, &mut self.anchor_window, at);
        self.skip = 0;
        self.cleans = 0;
        self.cleaning = 0;
    }
    pub fn burst(&self, p: &mut Plan<'_>, i: usize, at: Position, n: usize, radiant: bool) {
        let r = &p.roots[i];
        let index = match n {
            0 => 18,
            4 => 21,
            _ => 20,
        };
        let at = Position {
            root: at.root + 20,
            ..at
        };
        let mut h = Attack::new(
            r,
            format!("burst/{n}/electro"),
            Time::default(),
            index,
            "burst",
            Element::Electro,
        )
        .at(at);
        if matches!(n, 0 | 3) {
            h.application = Some(app(1.0));
        }
        p.emit(h);
        if radiant && matches!(n, 0 | 4) {
            let mut star = direct(
                Attack::new(
                    r,
                    format!("burst/{n}/stellar"),
                    Time::default(),
                    index + 1,
                    "burst",
                    Element::Electro,
                )
                .at(at),
            );
            star.data.state["danicaRadiance"] = json!(true);
            p.emit(star);
        }
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize) {
        let r = &p.roots[i];
        let t = r.at.time;
        let anchored = t < self.anchor;
        match r.name() {
            "skill" => {
                if !anchored {
                    self.form(p, r.role, r.at, 0);
                    self.skip = 0;
                    self.cleans = 0;
                    self.cleaning = 0;
                    self.change(p, r.role, r.at, r.id(), 0, "anchor");
                    self.place(p, r.role, r.at);
                }
                p.hit(
                    Attack::new(r, "skill", Time::default(), 9, "skill", Element::Electro)
                        .attachment(app(1.0)),
                );
            }
            "burst" => {
                let radiant = engine.special.state().radiance;
                if radiant && anchored && self.form > 0 {
                    close(p, &mut self.burst, r.at);
                    self.burst = Some(p.window(
                        r.role,
                        &format!("danica.burst/{}", self.form),
                        after(r.at),
                        Time::ms(20000),
                    ));
                }
                if radiant && self.form == 2 {
                    self.change(p, r.role, r.at, r.id(), 100, "burst");
                }
                for n in 0..5 {
                    let at = Position {
                        time: t + Time::ms(2000 + 100 * n as u64),
                        root: r.at.root + 20,
                        ..r.at
                    };
                    p.schedule(
                        at,
                        format!("{}/burst/{n}", r.id()),
                        Task::Glimmer(Timer::DanicaBurst(i, n, radiant)),
                    );
                }
            }
            "clean" => {
                if anchored && self.heart >= 100 && self.form != 1 {
                    self.clean(p, i, false)
                }
            }
            "clean.order" => {
                if t < self.order {
                    self.clean(p, i, true)
                }
            }
            id if id.starts_with("normal.") => {
                let stage = usize::from(id.as_bytes()[7] - b'1');
                let stage = if anchored {
                    (stage + self.skip).min(3)
                } else {
                    stage
                };
                for n in 0..if stage == 2 { 2 } else { 1 } {
                    let mut h = Attack::new(
                        r,
                        format!("normal/{n}"),
                        Time::default(),
                        if anchored { 14 + stage } else { stage },
                        "normal",
                        if anchored {
                            Element::Electro
                        } else {
                            Element::Physical
                        },
                    );
                    if anchored {
                        h.data.state = json!({"danicaForm":2,"danicaAnchoredNormal":n==0});
                        h.application = Some(grouped("danica.normal", 3, 2500));
                    }
                    p.hit(h);
                }
            }
            id if !anchored => {
                let (category, index) = if id == "charged" {
                    ("charged", 4)
                } else if id == "charged.end" {
                    ("charged", 5)
                } else {
                    crate::rotation::freeze::normal(id, 5)
                };
                p.hit(Attack::new(
                    r,
                    id,
                    Time::default(),
                    index,
                    category,
                    Element::Physical,
                ));
            }
            _ => {}
        }
    }
    pub fn before(&self, p: &Plan<'_>, engine: &Engine<'_>, h: &mut Attack) {
        let Some(role) = p.role("Danica") else {
            return;
        };
        let s = &mut h.data;
        let form = if s.at.time < self.anchor {
            self.form
        } else {
            0
        };
        if super::conduct(s) {
            s.state["danicaOde"] = json!(self.odes[s.role]);
        }
        if s.role == role {
            s.params = json!({"Danica":{"form":s.state["danicaForm"].as_u64().unwrap_or(form as u64),
                "radiance":s.state["danicaRadiance"]==true||engine.special.state().radiance,"ode":self.odes[role],
                "burst_active":false,"cleaning_stacks":0,"order":s.index==23}});
        }
    }
    pub fn after(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &Attack) {
        let Some(role) = p.role("Danica") else {
            return;
        };
        let s = &h.data;
        let t = s.at.time;
        let c = &p.rotation.characters[role];
        if s.role != role
            && s.role == engine.active
            && t < self.anchor
            && matches!(s.element, Element::Cryo | Element::Electro)
        {
            if t >= self.coord {
                self.coord = t + Time::ms(1500);
                let mut coord = p
                    .child(
                        s,
                        "danica/anchor",
                        Time::default(),
                        role,
                        12,
                        "skill",
                        Element::Electro,
                    )
                    .attachment(grouped("danica.anchor", 3, 2500));
                coord.data.at.root += 20;
                coord.data.state["danicaForm"] = json!(1);
                p.hit(coord);
            }
            if self.form != 2 && t >= self.heart_ready {
                self.heart_ready = t + Time::ms(100);
                self.change(p, role, s.at, &s.action, self.heart + 50, "teammate");
            }
        }
        if s.role == role && s.state["danicaAnchoredNormal"] == true && self.form != 1 {
            self.change(
                p,
                role,
                s.at,
                &s.action,
                self.heart + 25 * (1 + self.cleaning),
                "normal",
            );
        }
        if super::conduct(s) {
            if c.constellation >= 4
                && s.role != role
                && s.role == engine.active
                && p.covered("danica.shield", s.at)
                && t >= self.team_energy
            {
                self.team_energy = t + Time::ms(3500);
                for recipient in 0..4 {
                    if recipient != s.role {
                        grant(p, recipient, s.at, &s.action, 3., "danica.shield");
                    }
                }
            }
            if c.constellation >= 2 {
                self.odes[s.role] =
                    self.odes[s.role].saturating_sub(if s.role == role && self.form == 2 {
                        2
                    } else {
                        1
                    });
            }
        }
    }
}
