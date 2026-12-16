use super::{after, grouped, Attack, Plan, Task, Timer};
use crate::rotation::Resource;
use crate::timeline::{Element, Engine, Position, Time};
use serde_json::json;

#[derive(Default)]
pub(super) struct Vesna {
    until: Time,
    token: usize,
    essence: u8,
    stage: u8,
    highest: u8,
    transpose_from: Time,
    transpose_until: Time,
    stacks: [Time; 6],
    stance_window: Option<usize>,
    stack_windows: Vec<usize>,
}

impl Vesna {
    fn change(&mut self, p: &mut Plan<'_>, i: usize, at: Position, n: u8, reason: &str) {
        let old = self.essence;
        self.essence = n.min(18);
        p.resources.push(Resource {
            at,
            role: p.role("Vesna").unwrap(),
            action: p.roots[i].id().into(),
            resource: "vesna.essence".into(),
            before: f64::from(old) / 6.,
            after: f64::from(self.essence) / 6.,
            reason: reason.into(),
            enabled: true,
        });
    }
    fn stack(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        if p.rotation.characters[r.role].talent1() {
            self.stacks.rotate_right(1);
            self.stacks[0] = r.at.time + Time::ms(20000);
            if self.stack_windows.len() == 6 {
                let k = self.stack_windows.remove(0);
                if p.windows[k].covers(r.at) {
                    p.windows[k].close_after(r.at);
                }
            }
            self.stack_windows.push(p.window(
                r.role,
                "vesna.discipline",
                after(r.at),
                Time::ms(20000),
            ));
        }
    }
    fn clear_stacks(&mut self, p: &mut Plan<'_>, at: Position) {
        self.stacks = [Time::default(); 6];
        for k in self.stack_windows.drain(..) {
            if p.windows[k].covers(at) {
                p.windows[k].close_after(at);
            }
        }
    }
    pub fn exit(&mut self, p: &mut Plan<'_>, i: usize, at: Position, expire: bool, switched: bool) {
        if expire && self.token != i {
            return;
        }
        if switched {
            self.clear_stacks(p, at);
            self.transpose_until = Time::default();
        }
        if let Some(k) = self
            .stance_window
            .take()
            .filter(|&k| p.windows[k].covers(at))
        {
            p.windows[k].close_after(at);
        }
        self.until = Time::default();
        self.change(p, i, at, 0, "exit");
    }
    fn feathers(p: &mut Plan<'_>, i: usize, delay: Time, count: u8) {
        if count == 0 {
            return;
        }
        let r = &p.roots[i];
        let at = Position {
            time: r.at.time + delay + Time::ms(500),
            root: r.at.root + 20,
            ..r.at
        };
        p.schedule(
            at,
            format!("{}/pinion", r.id()),
            Task::Wind(Timer::Pinion(i, count)),
        );
    }
    pub fn pinion(&mut self, p: &mut Plan<'_>, i: usize, at: Position, count: u8) {
        if at.time >= self.until {
            return;
        }
        for n in 0..count {
            self.change(p, i, at, self.essence + 1, "pinion");
            p.hit(
                Attack::new(
                    &p.roots[i],
                    format!("pinion/{n}"),
                    Time::default(),
                    16,
                    "skill",
                    Element::Anemo,
                )
                .at(after(after(at)))
                .attachment(grouped("vesna.spirit", 2, 2000)),
            );
        }
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        let t = r.at.time;
        let c = &p.rotation.characters[r.role];
        let live = t < self.until;
        let attack = |key: &str, ms, index, category: &str| {
            let mut h = Attack::new(r, key, Time::ms(ms), index, category, Element::Anemo);
            h.data.at = after(h.data.at);
            h
        };
        if r.name() == "burst" {
            self.change(p, i, r.at, self.essence + 6, "burst");
            self.stack(p, i);
            p.hit(attack("burst", 2100, 17, "burst"));
            return;
        }
        let skill = r.name() == "skill";
        if c.constellation >= 6
            && (skill || r.name().starts_with("normal."))
            && t >= self.transpose_from
            && t < self.transpose_until
        {
            self.transpose_until = Time::default();
            p.hit(attack("transpose/body", 450, 18, "skill"));
            p.hit(attack("transpose/spirit", 450, 19, "skill"));
            if live {
                Self::feathers(p, i, Time::ms(450), 3);
            }
            p.completions[i] = t + Time::ms(450);
        } else if skill && !live {
            self.change(p, i, r.at, self.essence + 12, "skill");
            self.until = t + Time::ms(15000);
            self.token = i;
            self.stage = 1;
            self.highest = 0;
            self.stance_window =
                Some(p.window(r.role, "vesna.stance", after(r.at), Time::ms(15000)));
            self.clear_stacks(p, r.at);
            if c.constellation >= 2 && c.talent1() {
                for _ in 0..6 {
                    self.stack(p, i);
                }
            }
            let at = Position {
                time: self.until,
                root: r.at.root + 20,
                ..r.at
            };
            p.schedule(
                at,
                format!("{}/expire", r.id()),
                Task::Wind(Timer::Exit(i, true)),
            );
            p.hit(attack("initial", 600, 10, "skill"));
            p.completions[i] = t + Time::ms(600);
        } else if skill {
            let free = c.constellation >= 1 && self.stage == 3 && self.highest == 0;
            if !free && self.essence < 6 {
                p.completions[i] = t;
                return;
            }
            self.stack(p, i);
            self.change(
                p,
                i,
                r.at,
                if free { self.essence } else { self.essence - 6 },
                "windborne",
            );
            match self.stage {
                1 => {
                    p.hit(attack("stage1", 400, 11, "skill"));
                    p.completions[i] = t + Time::ms(400);
                }
                2 => {
                    for idx in [12, 13] {
                        p.hit(attack(&format!("stage2/{idx}"), 650, idx, "skill"));
                    }
                    p.completions[i] = t + Time::ms(650);
                }
                _ => {
                    for n in 0..5 {
                        p.hit(attack(
                            &format!("stage3/{n}"),
                            800 + n * 125,
                            if n == 4 { 15 } else { 14 },
                            "skill",
                        ));
                    }
                    self.highest += 1;
                    let end = t + Time::ms(1300);
                    if c.constellation >= 6 {
                        self.transpose_from = end;
                        self.transpose_until = end + Time::ms(5000);
                    }
                    if self.highest >= if c.constellation >= 1 { 4 } else { 3 } {
                        let at = Position {
                            time: end + Time::frames(1),
                            root: r.at.root + 20,
                            ..r.at
                        };
                        p.schedule(
                            at,
                            format!("{}/exit", r.id()),
                            Task::Wind(Timer::Exit(i, false)),
                        );
                    }
                }
            }
            self.stage = (self.stage + 1).min(3);
        } else {
            let (category, index) = crate::rotation::freeze::normal(r.name(), 6);
            let delay = if index == 2 {
                r.offset - Time::ms(50)
            } else {
                r.offset
            };
            for part in 0..if index == 2 { 2 } else { 1 } {
                let mut h = Attack::new(
                    r,
                    format!("attack/{part}"),
                    delay + Time::ms(part * 50),
                    index,
                    category,
                    Element::Anemo,
                );
                h.data.at = Position {
                    step: if delay == Time::default() { 2 } else { 1 },
                    ..h.data.at
                };
                if index == 2 {
                    h.data.talent_share = 0.5;
                }
                p.hit(h);
            }
            let count = match index {
                0..=5 => [1, 1, 2, 1, 1, 3][index],
                7 => 0,
                _ => 2,
            };
            if live {
                Self::feathers(p, i, delay, count);
            }
        }
    }
    pub fn before(&self, p: &Plan<'_>, engine: &Engine<'_>, h: &mut Attack) {
        let s = &mut h.data;
        let stance = s.at.time < self.until;
        let radiance = engine.special.state().swirl_radiance;
        let ac = p
            .encounter
            .actors
            .iter()
            .filter(|&&e| matches!(e, Element::Anemo | Element::Cryo))
            .count();
        let discipline = self.stacks.iter().filter(|&&end| s.at.time < end).count();
        s.params = json!({"Vesna":{"stance":stance,"radiance":radiance,"disciplinary_stacks":discipline,
            "anemo_cryo_count":ac,"other_count":4-ac,"flat_inside_discipline":false}});
        match s.index {
            13 | 14 | 15 | 17 | 19 if radiance => s.model = Some("direct.stellarSwirl".into()),
            13 | 14 | 15 | 16 | 17 | 19 => {
                h.application = Some(grouped(
                    if s.index == 17 {
                        "vesna.burst"
                    } else {
                        "vesna.spirit"
                    },
                    2,
                    2000,
                ))
            }
            0..=9 if !stance => s.element = Element::Physical,
            7 => {}
            0..=9 => h.application = Some(grouped(&format!("vesna.{}", s.category), 3, 2500)),
            _ => h.application = Some(grouped("vesna.skill", 3, 2500)),
        }
    }
}
