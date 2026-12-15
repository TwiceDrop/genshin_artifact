use super::{app, grouped, Attack, Plan, Task, Timer, CONDUCT, SWIRL};
use crate::rotation::Resource;
use crate::timeline::{Element, Engine, Position, Time};
use serde_json::json;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Tick {
    Start,
    Cool(u8),
    Heat,
    Sweep,
    Ray,
    RayHeat,
    Overload,
}

fn schedule(p: &mut Plan<'_>, i: usize, time: Time, tick: Tick) {
    let r = &p.roots[i];
    let phase = match tick {
        Tick::Sweep => 14,
        Tick::Ray => 12,
        Tick::RayHeat => 30,
        _ => 10,
    };
    let at = Position {
        time,
        root: r.at.root + phase,
        order: 0,
        step: 0,
    };
    p.schedule(
        at,
        format!("{}/{tick:?}", r.id()),
        Task::Stellar(Timer::Power(i, tick)),
    );
}

fn star(mut h: Attack, swirl: bool) -> Attack {
    if !swirl {
        return h.model(CONDUCT);
    }
    h.data.index = match h.data.index {
        5 => 18,
        11 => 19,
        14 => 20,
        15 => 21,
        17 => 22,
        _ => unreachable!(),
    };
    h.model(SWIRL)
}

#[derive(Default)]
pub(super) struct Sandrone {
    current: Option<usize>,
    holding: bool,
    decoding: bool,
    terminal: bool,
    hover: Time,
    clock: Time,
    heat: f64,
    cooled: f64,
    tactics: Vec<f64>,
    over: bool,
    rays: usize,
    serial: usize,
    c4: Time,
    window: Option<usize>,
}

impl Sandrone {
    fn power(
        &mut self,
        p: &mut Plan<'_>,
        at: Position,
        role: usize,
        value: f64,
        cooling: Option<(Time, f64)>,
    ) {
        let before = self.heat;
        self.heat = value.clamp(0., 100.);
        if p.rotation.characters[role].talent1() {
            let total = self.cooled + (before - self.heat).max(0.);
            let gain = ((total + 1e-9) / 10.).floor().min(10.) as usize;
            for n in 1..=gain {
                let time = if let Some((start, rate)) = cooling {
                    start.seconds() + (10. * n as f64 - self.cooled) / rate
                } else {
                    at.time.seconds()
                };
                if self.tactics.len() == 10 {
                    self.tactics.remove(0);
                }
                self.tactics.push(time + 60.);
            }
            self.cooled = (total - gain as f64 * 10.).max(0.);
        }
        if self.heat >= 100. {
            self.over = true;
        } else if self.heat < 50. {
            self.over = false;
        }
        if cooling.is_none() && before != self.heat {
            let i = self.current.unwrap();
            p.resources.push(Resource {
                at,
                role,
                action: p.roots[i].id().into(),
                resource: "sandrone.power".into(),
                reason: "功率".into(),
                before,
                after: self.heat,
                enabled: true,
            });
        }
    }
    pub fn advance(&mut self, p: &mut Plan<'_>, at: Position, active: usize) {
        let Some(role) = p.role("Sandrone") else {
            return;
        };
        let start = self.clock.max(self.hover);
        if !self.decoding && at.time > start {
            let rate = if role == active { 5.0 } else { 15.0 };
            self.power(
                p,
                at,
                role,
                self.heat - (at.time - start).seconds() * rate,
                Some((start, rate)),
            );
        }
        self.clock = at.time;
    }
    fn stop(&mut self, p: &mut Plan<'_>, at: Position) {
        self.current = None;
        self.decoding = false;
        self.holding = false;
        self.hover = Time::default();
        if let Some(i) = self.window.take() {
            p.windows[i].close_after(at);
        }
    }
    pub fn leave(&mut self, p: &mut Plan<'_>, from: usize, to: usize, at: Position) {
        if from != to && p.rotation.characters[from].name == "Sandrone" {
            self.stop(p, at);
        }
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize) {
        let r = &p.roots[i];
        let at = r.at;
        let t = at.time;
        let c = &p.rotation.characters[r.role];
        self.stop(p, at);
        self.current = Some(i);
        let state = engine.special.state();
        let stellar = state.radiance || state.swirl_radiance;
        match r.name() {
            "charged" => {
                self.holding = true;
                self.rays = 0;
                self.serial = 0;
                self.terminal = !p.roots[i + 1..]
                    .iter()
                    .any(|a| a.role != r.role || a.name() != "switch");
                p.completions[i] = t;
                if self.over && self.terminal {
                    self.sweep(p, i, t, 6);
                    self.holding = false;
                } else {
                    schedule(
                        p,
                        i,
                        t + Time::ms(500),
                        if self.over {
                            Tick::Overload
                        } else {
                            Tick::Start
                        },
                    );
                }
            }
            "skill" => {
                let over = c.talent1() && stellar && self.heat > 50.;
                self.power(p, at, r.role, self.heat - 40., None);
                self.hover = t + Time::ms(6000);
                schedule(p, i, t + Time::ms(100), Tick::Cool(1));
                for part in 0..2 {
                    let mut h = Attack::new(
                        r,
                        format!("skill/{part}"),
                        Time::ms(200 + 200 * part),
                        if part == 1 && stellar { 11 } else { 10 },
                        "skill",
                        Element::Cryo,
                    );
                    if part == 1 && stellar {
                        h.data.state["sandroneOvercharge"] = json!(over);
                        h = star(h, state.swirl_radiance);
                    } else {
                        h = h.attachment(grouped("sandrone.skill", 3, 2500));
                    }
                    p.hit(h);
                }
            }
            "burst" => {
                let tactics = if c.talent1() && stellar {
                    self.tactics
                        .iter()
                        .filter(|&&end| end > t.seconds())
                        .count()
                } else {
                    0
                };
                if stellar {
                    self.tactics.clear();
                }
                for n in 0..3 {
                    let mut h = Attack::new(
                        r,
                        format!("burst/{n}"),
                        Time::ms(2000 + n * 100),
                        12,
                        "burst",
                        Element::Cryo,
                    )
                    .attachment(grouped("sandrone.burst", 4, 3000));
                    h.data.talent_share = 1. / 3.;
                    p.hit(h);
                }
                let mut h = Attack::new(
                    r,
                    "burst/ray",
                    Time::ms(2600),
                    if stellar { 14 } else { 13 },
                    "burst",
                    Element::Cryo,
                );
                h.data.state["sandroneTactics"] = json!(tactics);
                p.hit(if stellar {
                    star(h, state.swirl_radiance)
                } else {
                    h.attachment(app(1.0))
                });
            }
            _ => {}
        }
    }
    fn sweep(&mut self, p: &mut Plan<'_>, i: usize, t: Time, index: usize) {
        let r = &p.roots[i];
        let mut h = Attack::new(
            r,
            format!("sweep/{}", self.serial),
            t - r.at.time,
            index,
            "charged",
            Element::Cryo,
        )
        .attachment(grouped("sandrone.sweep", 2, 1400));
        h.data.at.order = 0;
        h.data.at.step = 1;
        self.serial += 1;
        p.completions[i] = p.completions[i].max(t);
        p.hit(h);
    }
    pub fn timer(
        &mut self,
        p: &mut Plan<'_>,
        engine: &Engine<'_>,
        at: Position,
        i: usize,
        tick: Tick,
    ) {
        if self.current != Some(i) {
            return;
        }
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        let t = at.time;
        let scale = if c.constellation >= 1 { 0.5 } else { 1.0 };
        if let Tick::Cool(n) = tick {
            self.power(p, at, r.role, self.heat - 10., None);
            if n < 60 {
                schedule(p, i, t + Time::ms(100), Tick::Cool(n + 1));
            }
            return;
        }
        if !self.holding {
            return;
        }
        match tick {
            Tick::Overload if self.over => {
                self.sweep(p, i, t, 6);
                schedule(p, i, t + Time::ms(500), Tick::Overload);
            }
            Tick::Start | Tick::Overload => {
                self.decoding = true;
                self.rays = 0;
                self.window = Some(p.window(
                    r.role,
                    "sandrone.decoding",
                    super::after(at),
                    p.encounter.end - t,
                ));
                schedule(p, i, t + Time::ms(200), Tick::Heat);
                schedule(p, i, t, Tick::Sweep);
                schedule(p, i, t + Time::ms(1000), Tick::Ray);
            }
            Tick::Heat | Tick::RayHeat if self.decoding => {
                let amount = if matches!(tick, Tick::Heat) { 4. } else { 12. };
                self.power(p, at, r.role, self.heat + amount * scale, None);
                if self.over {
                    self.decoding = false;
                    if let Some(j) = self.window.take() {
                        p.windows[j].close_after(at);
                    }
                    if self.terminal {
                        self.holding = false;
                    } else {
                        schedule(p, i, t + Time::ms(500), Tick::Overload);
                    }
                } else if matches!(tick, Tick::Heat) {
                    schedule(p, i, t + Time::ms(200), Tick::Heat);
                }
            }
            Tick::Sweep if self.decoding => {
                self.sweep(p, i, t, 3);
                schedule(p, i, t + Time::frames(20), Tick::Sweep);
            }
            Tick::Ray if self.decoding => {
                let state = engine.special.state();
                let stellar = state.radiance || state.swirl_radiance;
                self.rays += 1;
                let extra = c.constellation >= 6 && (3..=6).contains(&self.rays);
                for n in 0..=usize::from(extra) {
                    let index = if n == 1 { 16 } else { 4 } + usize::from(stellar);
                    let time = t + Time::ms(n as u64 * 200);
                    let mut hit = Attack::new(
                        r,
                        format!("ray/{}/{}", self.serial, n),
                        time - r.at.time,
                        index,
                        "charged",
                        Element::Cryo,
                    );
                    hit.data.at.order = 0;
                    hit.data.at.step = u32::from(n == 0);
                    hit.data.state["sandroneRayStacks"] = json!(self.rays.min(3));
                    if stellar {
                        hit = star(hit, state.swirl_radiance);
                    } else if n == 0 {
                        hit = hit.attachment(app(1.));
                    }
                    p.completions[i] = p.completions[i].max(time);
                    p.hit(hit);
                }
                self.serial += 1;
                schedule(p, i, t, Tick::RayHeat);
                schedule(p, i, t + Time::ms(1000), Tick::Ray);
            }
            _ => {}
        }
    }
    pub fn prepare(&self, p: &Plan<'_>, h: &mut Attack) {
        let s = &mut h.data;
        let c = &p.rotation.characters[s.role];
        s.params = json!({"Sandrone":{"stellar_base_active":false,"em_conversion_active":c.talent2(),"c1_team_stellar":false,"c6_elevate_active":false}});
        s.config = json!({"Sandrone":{"stellarconduct_hits":0,"c2_ray_stacks":s.state["sandroneRayStacks"].as_u64().unwrap_or(0),
            "prism_overcharge":s.state["sandroneOvercharge"]==true,"burst_tactics_stacks":s.state["sandroneTactics"].as_u64().unwrap_or(0)}});
        s.state["heat"] = json!(self.heat);
    }
    pub fn after(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &Attack) {
        let s = &h.data;
        if matches!(s.index, 15 | 21)
            || s.at.time < self.c4
            || p.rotation.characters[s.role].constellation < 4
            || !matches!(s.model.as_deref(), Some(CONDUCT | SWIRL))
        {
            return;
        }
        self.c4 = s.at.time + Time::ms(4000);
        let mut child = p.child(
            s,
            "sandrone.c4",
            Time::default(),
            s.role,
            15,
            "other",
            Element::Cryo,
        );
        child.data.at.root += 20;
        p.follow(s, star(child, engine.special.state().swirl_radiance));
    }
}
