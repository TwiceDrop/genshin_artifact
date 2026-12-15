use super::{app, grouped, Attack, Plan, Task, Timer};
use crate::rotation::{Heal, HpDrain};
use crate::timeline::{Element, Position, Time};
use serde_json::json;

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    let t = r.at.time;
    let mut pneuma = false;
    let mut arkhe = [Time::default(); 2];
    let mut expires = Time::default();
    for a in p.roots[..i].iter().filter(|a| a.role == r.role) {
        match a.name() {
            "charged" => pneuma = !pneuma,
            "skill" => expires = a.at.time + Time::ms(30000),
            id if id.starts_with("normal.") && a.at.time >= arkhe[pneuma as usize] => {
                arkhe[pneuma as usize] = a.at.time + Time::ms(6000);
            }
            _ => {}
        }
    }
    let alignment = |pneuma| if pneuma { "pneuma" } else { "ousia" };
    let start = match r.name() {
        "skill" => {
            expires = t + Time::ms(30000);
            p.completions[i] = t;
            if !pneuma {
                p.completions[i] = t + Time::ms(300);
                p.hit(
                    Attack::new(r, "bubble", Time::ms(300), 9, "skill", Element::Hydro)
                        .attachment(app(1.0)),
                );
            }
            t + Time::frames(if pneuma { 10 } else { 18 })
        }
        "burst" => {
            p.window(r.role, "fanfare", r.at, Time::ms(18000));
            p.hit(
                Attack::new(r, "burst", Time::ms(2000), 14, "burst", Element::Hydro)
                    .attachment(app(1.0)),
            );
            return;
        }
        id => {
            let (category, index) = super::normal(id, 4);
            let mut hit = Attack::new(r, id, Time::default(), index, category, Element::Physical);
            hit.data.state["arkhe"] = json!(alignment(pneuma));
            p.hit(hit);
            p.completions[i] = t;
            if category == "normal" && t >= arkhe[pneuma as usize] {
                p.completions[i] = t + Time::ms(500);
                let mut bonus = Attack::new(r, "arkhe", Time::ms(500), 8, "normal", Element::Hydro);
                bonus.data.state["arkhe"] = json!(alignment(pneuma));
                p.hit(bonus);
            }
            if id != "charged" {
                return;
            }
            pneuma = !pneuma;
            t
        }
    };
    let next = p.roots[i + 1..]
        .iter()
        .find(|a| a.role == r.role && matches!(a.name(), "skill" | "charged"));
    let end = next.map_or(expires, |a| expires.min(a.at.time));
    if start >= end {
        return;
    }
    if pneuma {
        p.window(
            r.role,
            "furinaSinger",
            Position {
                time: start,
                ..r.at
            },
            end - start,
        );
        return;
    }
    let live = |t| t < end || (t == end && next.is_some_and(|a| a.at.time == t));
    for (index, first, period, flight, ratio, phase) in [
        (11, 72.3333, 97.5858, 20, 0.016, 21),
        (10, 74.5, 202.138, 40, 0.024, 22),
        (12, 71.5926, 313.859, 41, 0.036, 23),
    ] {
        for n in 0.. {
            let frames: f64 = first + n as f64 * period;
            let shot = start + Time::frames(frames.round() as u64);
            let time = shot + Time::frames(flight);
            if !live(shot) || !p.inside(shot) {
                break;
            }
            let part = format!("salon-{index}/{n}");
            let at = Position {
                time: shot,
                root: r.at.root + phase,
                order: -1,
                ..r.at
            };
            p.hp_drains.push(HpDrain {
                at,
                role: r.role,
                action: r.id().into(),
                part: part.clone(),
                ratio,
                current_hp: false,
            });
            if live(time) {
                let mut hit = Attack::new(r, part, time - t, index, "skill", Element::Hydro);
                hit.data.at.root = r.at.root + phase;
                hit.data.state = json!({"hpDrain":ratio,"hpDrainTime":shot,"arkhe":"ousia"});
                p.hit(hit.attachment(if index == 12 {
                    app(1.0)
                } else {
                    grouped(&format!("furina.salon.{index}"), 2, 30000)
                }));
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Furina {
    until: Time,
    ready: Time,
    uses: usize,
    expires: Time,
    next: Option<Time>,
}

impl Furina {
    pub fn skill(&mut self, t: Time) {
        self.until = t + Time::ms(10000);
        self.uses = 0;
    }
    fn schedule(&mut self, p: &mut Plan<'_>, t: Time, id: &str, role: usize) {
        let at = Position {
            time: t,
            root: i32::MIN,
            order: 0,
            step: 0,
        };
        self.next = Some(t);
        p.schedule(
            at,
            format!("furina/heal/{id}"),
            Task::Freeze(Timer::Furina(id.to_owned(), role)),
        );
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, at: Position, id: String, role: usize) {
        if self.next != Some(at.time) {
            return;
        }
        self.next = None;
        if at.time <= self.expires && p.inside(at.time) {
            self.schedule(p, at.time + Time::ms(1000), &id, role);
            p.heals.push(Heal {
                at,
                role,
                action: id,
                healing: "furina_c6".into(),
                recipients: vec![0, 1, 2, 3],
            });
        }
    }
    pub fn prepare(&mut self, p: &mut Plan<'_>, h: &mut Attack) {
        let s = &mut h.data;
        let t = s.at.time;
        let c = &p.rotation.characters[s.role];
        let active = c.constellation >= 6
            && t < self.until
            && self.uses < 6
            && matches!(&*s.category, "normal" | "charged" | "plunge");
        let pneuma = s.state["arkhe"] == "pneuma";
        let infused = active && !matches!(s.index, 5 | 8);
        s.params = super::neutral("Furina");
        s.config = json!({"Furina":{"hp_above50_count":if s.state.get("hpDrain").is_some(){None}else{Some(0)},
            "c6_after_e":active,"c6_pneuma":infused&&pneuma}});
        if !active {
            return;
        }
        s.element = Element::Hydro;
        if s.index == 8 {
            s.state["hpRatioBonus"] = json!(0.18);
            return;
        }
        if s.index == 5 {
            return;
        }
        h.application = Some(if s.category == "plunge" {
            app(1.0)
        } else {
            grouped(&format!("furina.{}", s.category), 3, 2500)
        });
        if t < self.ready {
            return;
        }
        self.ready = t + Time::ms(100);
        self.uses += 1;
        if pneuma {
            p.hp_drains.push(HpDrain {
                at: Position {
                    step: s.at.step + 1,
                    ..s.at
                },
                role: s.role,
                action: s.action.clone(),
                part: s.part.clone(),
                ratio: 0.01,
                current_hp: true,
            });
        } else {
            if t >= self.expires {
                self.schedule(p, t + Time::ms(1000), &s.action, s.role);
            }
            self.expires = t.max(self.expires) + Time::ms(2900);
        }
    }
}
