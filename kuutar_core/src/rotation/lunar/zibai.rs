use super::{app, grouped, Attack, Plan, Tag, DIRECT};
use crate::rotation::Resource;
use crate::timeline::{Element, Position, Time};
use serde_json::json;

#[derive(Default)]
pub(super) struct Zibai {
    role: usize,
    constellation: u8,
    full: bool,
    cycle: bool,
    cycle_window: Option<usize>,
    window: Option<usize>,
    until: Time,
    origin: Time,
    last: Time,
    light: f64,
    used: u8,
    reaction_ready: Time,
    normal_ready: Time,
    c4: bool,
    excess: f64,
    excess_until: Time,
}

impl Zibai {
    pub fn new(plan: &mut Plan<'_>, role: usize, full: bool) -> Self {
        let first = plan
            .roots
            .iter()
            .find(|r| r.role == role && r.is_cast("skill"));
        let mut state = Self {
            role,
            full,
            constellation: plan.rotation.characters[role].constellation,
            ..Self::default()
        };
        if first.is_some_and(|r| r.name() == "skill.cycle") {
            state.cycle(
                plan,
                Position {
                    time: Time::default(),
                    root: i32::MIN,
                    step: 0,
                    order: 0,
                },
                true,
            );
        }
        state
    }

    fn cycle(&mut self, plan: &mut Plan<'_>, at: Position, on: bool) {
        if self.cycle == on {
            return;
        }
        self.cycle = on;
        if self.constellation < 6 {
            return;
        }
        if on {
            let start = Position {
                step: at.step + 1,
                ..at
            };
            let duration = plan.encounter.end - at.time + Time::from_ticks(1);
            self.cycle_window = Some(plan.window(self.role, "zibai.cycle", start, duration));
        } else if let Some(index) = self.cycle_window.take() {
            plan.windows[index].close_after(at);
        }
    }

    fn available(&self) -> bool {
        self.used < if self.constellation >= 1 { 5 } else { 4 }
    }
    fn active(&self, t: Time) -> bool {
        self.available() && t < self.until
    }
    fn gain(&mut self, amount: f64) {
        self.light =
            (self.light + amount * if self.constellation == 6 { 1.5 } else { 1.0 }).min(100.0);
    }
    fn advance(&mut self, t: Time) {
        let tick = |time: Time| (time.ticks().saturating_sub(self.origin.ticks())) / 300;
        if self.available() {
            self.gain(tick(t.min(self.until)).saturating_sub(tick(self.last)) as f64);
        }
        self.last = t;
    }
    fn record(&mut self, plan: &mut Plan<'_>, at: Position) {
        let live = self.active(at.time);
        if let Some(i) = self
            .window
            .filter(|&i| plan.windows[i].end >= at.time && plan.windows[i].end_at.is_none())
        {
            if live {
                plan.windows[i].end = self.until;
            } else {
                plan.windows[i].close_after(at);
            }
        } else if live {
            self.window = Some(plan.window(
                self.role,
                "月转时隙",
                Position {
                    step: at.step + 1,
                    ..at
                },
                self.until - at.time,
            ));
        }
    }
    pub fn leave(&mut self, plan: &mut Plan<'_>, from: usize, to: usize, at: Position) {
        if from == self.role && from != to {
            self.advance(at.time);
            self.until = at.time;
            self.c4 = false;
            self.cycle(plan, at, false);
            self.record(plan, at);
        }
    }
    pub fn reaction(&mut self, t: Time) {
        if !self.full {
            return;
        }
        self.advance(t);
        if self.active(t) && t >= self.reaction_ready {
            self.gain(35.0);
            self.reaction_ready = t + Time::ms(4000);
        }
    }

    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        let t = r.at.time;
        self.advance(t);
        let zero = Time::default();
        let geo = Element::Geo;
        match r.name() {
            "skill" | "skill.cycle" => {
                self.cycle(p, r.at, r.name() == "skill.cycle");
                self.origin = t;
                self.until = t + Time::ms(15000);
                self.used = 0;
                self.reaction_ready = zero;
                self.normal_ready = zero;
                self.c4 = false;
                if self.constellation >= 1 || self.cycle {
                    self.light = 100.0;
                }
            }
            "burst" => {
                if self.active(t) {
                    self.until = self.until + Time::ms(1700);
                }
                p.hit(
                    Attack::new(r, "first", Time::ms(1800), 16, "burst", geo).attachment(app(1.0)),
                );
                p.hit(Attack::new(r, "second", Time::ms(1800), 17, "burst", geo).model(DIRECT));
            }
            "stride" => {
                let before = self.light;
                let usable = self.active(t) && before >= 70.0;
                let first = self.constellation >= 1 && self.used == 0;
                let extra = if self.constellation == 6 {
                    (before - 70.0).max(0.0)
                } else {
                    0.0
                };
                if usable {
                    self.light = if self.constellation == 6 {
                        0.0
                    } else {
                        before - 70.0
                    };
                    self.excess = extra;
                    self.excess_until = t + Time::ms(3000);
                    self.used += 1;
                    self.reaction_ready = zero;
                }
                p.resources.push(Resource {
                    at: r.at,
                    role: r.role,
                    action: r.id().into(),
                    resource: "时隙浮光".into(),
                    before,
                    after: self.light,
                    reason: "灵驹飞踏".into(),
                    enabled: usable,
                });
                let delays = if self.cycle {
                    [zero; 2]
                } else {
                    [Time::frames(30), Time::frames(34)]
                };
                p.completions[i] = if usable { t + delays[1] } else { t };
                for (n, part) in ["first", "second"].into_iter().enumerate() {
                    let mut hit =
                        Attack::new(r, part, delays[n], 14 + n, "skill", geo).tag(Tag::Zibai {
                            phase: true,
                            initial: first && n == 1,
                            c4: false,
                            excess: Some(if self.cycle && self.constellation == 6 {
                                30.0
                            } else {
                                extra
                            }),
                        });
                    hit = if n == 0 {
                        hit.attachment(app(1.0))
                    } else {
                        hit.model(DIRECT)
                    };
                    if usable {
                        p.hit(hit)
                    } else {
                        p.actions.push(hit.action(false))
                    }
                }
            }
            id if id.starts_with("normal.") || id == "charged" => {
                let n = if id == "charged" {
                    4
                } else {
                    (id.as_bytes()[7] - b'1') as usize
                };
                let phase = self.active(t);
                let (element, label) = if phase {
                    (geo, "Geo")
                } else {
                    (Element::Physical, "Physical")
                };
                let frames: &[u64] = [&[11][..], &[12], &[17, 27], &[27], &[32, 32]][n];
                let extra = phase && self.full && n == 3;
                let delay = |frames| {
                    if self.cycle {
                        zero
                    } else {
                        Time::frames(frames)
                    }
                };
                p.completions[i] = t + delay(if extra { 47 } else { *frames.last().unwrap() });
                for (part, &frame) in frames.iter().enumerate() {
                    let mut hit = Attack::new(
                        r,
                        format!("{label}/{part}"),
                        delay(frame),
                        n + if phase { 8 } else { 0 },
                        if n == 4 { "charged" } else { "normal" },
                        element,
                    )
                    .tag(Tag::Zibai {
                        phase,
                        initial: false,
                        c4: false,
                        excess: None,
                    });
                    if phase && (part == 0 || !self.cycle) {
                        hit = hit.attachment(grouped(
                            if n == 4 {
                                "zibai.charged"
                            } else {
                                "zibai.normal"
                            },
                            3,
                            2500,
                        ));
                    }
                    p.hit(hit);
                }
                if extra {
                    let mut hit = Attack::new(r, "extra", delay(47), 13, "normal", geo)
                        .attachment(app(1.0))
                        .model(DIRECT)
                        .tag(Tag::Zibai {
                            phase: true,
                            initial: false,
                            c4: self.c4,
                            excess: None,
                        });
                    hit.data.at.root += 1;
                    p.hit(hit);
                    self.c4 = false;
                }
            }
            id => {
                let index = match id {
                    "plunge.collision" => 5,
                    "plunge.low" => 6,
                    "plunge" => 7,
                    _ => unreachable!(),
                };
                p.hit(Attack::new(r, id, zero, index, "plunge", Element::Physical));
            }
        }
        self.record(p, r.at);
    }

    pub fn before(&self, p: &Plan<'_>, hit: &mut Attack, selenic: bool) {
        let t = hit.data.at.time;
        let (phase, initial, c4, extra) = match hit.tag {
            Tag::Zibai {
                phase,
                initial,
                c4,
                excess,
            } => (phase, initial, c4, excess),
            _ => (self.active(t), false, false, None),
        };
        let excess = extra.unwrap_or(if self.cycle && self.constellation == 6 {
            30.0
        } else if t < self.excess_until {
            self.excess
        } else {
            0.0
        });
        let skill = p
            .roots
            .iter()
            .rev()
            .find(|r| r.role == self.role && r.is_cast("skill") && r.at <= hit.data.at);
        let blessed = selenic || skill.is_some_and(|r| t < r.at.time + Time::ms(4000));
        let kick = p.rotation.characters[self.role].talent1() && blessed;
        let count = |el| p.encounter.actors.iter().filter(|&&a| a == el).count();
        hit.data.config = json!({"Zibai":{"c1_rate":u8::from(initial)}});
        hit.data.params = json!({"Zibai":{"interval_mode":phase,"talent1_enabled":false,"other_geo":count(Element::Geo)-1,
            "hydro":count(Element::Hydro),"kick2_rate":u8::from(kick),"c1_rate":u8::from(initial),
            "c2_talent2_rate":u8::from(kick&&self.full),"c4_rate":u8::from(c4),"c6_light_excess":excess}});
    }

    pub fn hit(&mut self, h: &Attack) {
        if h.data.index == 14 && self.constellation >= 4 {
            self.c4 = true;
        }
        if h.data.category == "normal"
            && h.data.model.is_none()
            && matches!(h.tag, Tag::Zibai { phase: true, .. })
        {
            let t = h.data.at.time;
            self.advance(t);
            if self.active(t) && t >= self.normal_ready {
                self.gain(5.0);
                self.normal_ready = t + Time::ms(500);
            }
        }
    }
}
