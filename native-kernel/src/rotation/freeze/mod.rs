mod furina;
mod mona;
mod skirk;

use super::runtime::{app, grouped, Attack, Plan, Task};
use crate::timeline::{Element, Engine, Event, Position, Time};
use serde_json::json;

pub(crate) fn neutral(name:&str)->serde_json::Value {
    match name {
        "Furina"=>json!({"Furina":{"q_enable":false,"q_fanfare":0,"c2_overflow":0}}),
        "Escoffier"=>json!({"Escoffier":{"hydro_cryo_count":0,"after_burst":false}}),
        "Skirk"=>json!({"Skirk":{"death_crossing_stacks":0,"team_has_hydro_cryo":false,"c2_atk_bonus":false}}),
        "Vodyanitsa"=>json!({"Vodyanitsa":{"e_active":false,"song_active":false,"ordinary_mode":true,
                    "c1_active":false,"c2_active":false,"c4_stacks":0,"on_field":true}}),
        "Mona"=>json!("NoConfig"),
        _=>unreachable!("freeze role"),
    }
}

pub(super) enum Timer {
    Skirk(usize, skirk::Clock),
    Mona(usize),
    Furina(String, usize),
}

pub(super) fn normal(id: &str, charged: usize) -> (&'static str, usize) {
    match id {
        "charged" => ("charged", charged),
        "plunge.collision" => ("plunge", charged + 1),
        "plunge.low" => ("plunge", charged + 2),
        "plunge" => ("plunge", charged + 3),
        _ => ("normal", usize::from(id.as_bytes()[7] - b'1')),
    }
}

fn escoffier(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    let c = &p.rotation.characters[r.role];
    let t = r.at.time;
    if r.is_cast("skill") {
        let next = p.recast(i, "skill");
        let attach = || grouped("escoffier.skill", 6, 1500);
        p.hit(
            Attack::new(r, "initial", Time::frames(23), 7, "skill", Element::Cryo)
                .attachment(attach()),
        );
        let mut arkhe = Attack::new(r, "arkhe", Time::frames(83), 7, "skill", Element::Cryo);
        let ratios = [
            0.336, 0.3612, 0.3864, 0.42, 0.4452, 0.4704, 0.504, 0.5376, 0.5712, 0.6048, 0.6384,
            0.672, 0.714, 0.756, 0.798,
        ];
        arkhe.data.state = json!({"escoArkhe":true,"ratio":ratios[p.rotation.team_skill2(r.role,&p.encounter.actors)],"arkhe":"ousia"});
        p.hit(arkhe);
        for n in 0..21 {
            let fire = Time::frames(148 + (117 * n + 1) / 2);
            if next.is_some_and(|a| t + fire >= a.time) {
                break;
            }
            p.hit(
                Attack::new(
                    r,
                    format!("parfait/{n}"),
                    fire + Time::frames(5),
                    8,
                    "skill",
                    Element::Cryo,
                )
                .attachment(attach()),
            );
        }
    } else if r.is_cast("burst") {
        p.heal(i, t, "escoffier.initial", true);
        p.hit(
            Attack::new(r, "burst", Time::default(), 9, "burst", Element::Cryo)
                .attachment(app(2.0)),
        );
        if c.talent1() {
            let next = p.recast(i, "burst");
            for n in 1..=if c.constellation >= 4 { 15 } else { 9 } {
                let at = t + Time::ms(1000 * n);
                if next.is_some_and(|r| at >= r.time) {
                    break;
                }
                p.heal(i, at, "escoffier.tick", false);
            }
        }
    } else {
        let (category, index) = normal(r.name(), 3);
        let parts: &[f64] = if index == 2 { &[0.45, 0.55] } else { &[1.0] };
        for (part, &share) in parts.iter().enumerate() {
            let mut hit = Attack::new(
                r,
                format!("{}/{part}", r.name()),
                Time::default(),
                index,
                category,
                Element::Physical,
            );
            hit.data.talent_share = share;
            p.hit(hit);
        }
    }
}

fn vodyanitsa(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    let c = &p.rotation.characters[r.role];
    if r.name() == "skill" {
        let life = Time::ms(if c.constellation >= 2 { 25000 } else { 16000 });
        let next = p.recast(i, "skill");
        p.window(r.role, "vodySong", r.at, life);
        p.window(r.role, "vodyFlat", r.at, Time::ms(30000));
        for n in 0.. {
            let delay = Time::ms(1500 * n);
            let at = r.at.time + delay;
            if delay >= life || next.is_some_and(|a| at >= a.time) {
                break;
            }
            p.heal(i, at, "vodyanitsa.skill", false);
            if n % 2 == 0 {
                let (key, index) = if n == 0 {
                    ("skill".into(), 8)
                } else {
                    (format!("horn/{}", n / 2), 9)
                };
                p.hit(
                    Attack::new(r, key, delay, index, "skill", Element::Hydro).attachment(grouped(
                        "vodyanitsa.skill",
                        3,
                        2500,
                    )),
                );
            }
        }
    } else if r.name() == "burst" {
        p.hit(
            Attack::new(r, "burst", Time::default(), 11, "burst", Element::Hydro)
                .attachment(app(2.0)),
        );
    } else {
        let (category, index) = normal(r.name(), 4);
        let mut hit = Attack::new(
            r,
            r.name(),
            Time::default(),
            index,
            category,
            Element::Hydro,
        );
        if index != 5 {
            hit.application = Some(if index < 4 {
                grouped("vodyanitsa.normal", 3, 2500)
            } else {
                app(1.0)
            });
        }
        p.hit(hit);
    }
}

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    match &*p.rotation.characters[p.roots[i].role].name {
        "Mona" => mona::seed(p, i),
        "Furina" => furina::seed(p, i),
        "Escoffier" => escoffier(p, i),
        "Vodyanitsa" => vodyanitsa(p, i),
        "Skirk" => {}
        _ => unreachable!(),
    }
}

#[derive(Default)]
pub(super) struct State {
    skirk: skirk::Skirk,
    mona: mona::Mona,
    furina: furina::Furina,
    arkhe_ready: Time,
    parfait_until: Time,
    parfait_ready: Time,
    parfait_left: usize,
    platter: usize,
    song: [usize; 2],
}

impl State {
    pub fn cast(
        &mut self,
        p: &mut Plan<'_>,
        engine: &mut Engine<'_>,
        i: usize,
    ) -> Result<(), String> {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        match &*c.name {
            "Skirk" => self.skirk.cast(p, i),
            "Mona" if r.is_cast("burst") => self.mona.cast(p, engine, i)?,
            "Furina" if r.is_cast("skill") && c.constellation >= 6 => self.furina.skill(r.at.time),
            "Escoffier" if r.is_cast("skill") || r.is_cast("burst") => {
                if c.constellation >= 1
                    && c.talent2()
                    && p.encounter
                        .actors
                        .iter()
                        .all(|e| matches!(e, Element::Hydro | Element::Cryo))
                {
                    p.window(r.role, "escoffier.c1", r.at, Time::ms(15000));
                }
                if r.is_cast("skill") {
                    if c.constellation >= 2 {
                        self.platter = 5;
                        p.window(r.role, "escoffier.c2", r.at, Time::ms(15000));
                    }
                    if c.constellation >= 6 {
                        self.parfait_left = 6;
                        self.parfait_until = r.at.time + Time::ms(20000);
                    }
                }
            }
            "Vodyanitsa" if r.is_cast("skill") => {
                if c.talent1() {
                    engine
                        .special
                        .enable_wandering(Time::ms(if c.constellation >= 2 {
                            25000
                        } else {
                            16000
                        }));
                }
                if c.talent2() {
                    self.song = [25, 10];
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub fn leave(&mut self, p: &mut Plan<'_>, from: usize, to: usize, at: Position) {
        if from != to && p.rotation.characters[from].name == "Skirk" {
            self.skirk.leave(p, at);
        }
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, at: Position, timer: Timer) {
        match timer {
            Timer::Skirk(i, clock) => self.skirk.timer(p, i, at, clock),
            Timer::Mona(role) => self.mona.timer(p, engine, at.time, role),
            Timer::Furina(id, role) => self.furina.timer(p, at, id, role),
        }
    }
    pub fn before(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &mut Attack) -> bool {
        let c = &p.rotation.characters[h.data.role];
        match &*c.name {
            "Mona" => self.mona.prepare(p, engine, h),
            "Skirk" => self.skirk.before(p, h),
            "Furina" => self.furina.prepare(p, h),
            "Escoffier" => {
                h.data.params = neutral("Escoffier");
                if h.data.state["escoArkhe"] == true {
                    if h.data.at.time < self.arkhe_ready {
                        return false;
                    }
                    self.arkhe_ready = h.data.at.time + Time::ms(10000);
                }
            }
            "Vodyanitsa" => {
                h.data.params = neutral("Vodyanitsa");
                h.data.params["Vodyanitsa"]["on_field"]=json!(engine.active==h.data.role);
                h.data.config = json!({"Vodyanitsa":{"low_hp_heal":false}});
            }
            _ => {}
        }
        let s = &mut h.data;
        if c.name != "Escoffier"
            && engine.active == s.role
            && s.element == Element::Cryo
            && self.platter > 0
            && p.covered("escoffier.c2", s.at)
        {
            let used = self.platter.min(h.targets.len());
            self.platter -= used;
            s.state["escoTargets"] = json!(used);
        }
        let swirl = s.model.as_deref() == Some("direct.stellarSwirl");
        if (matches!(s.element, Element::Hydro | Element::Cryo) || swirl)
            && p.covered("vodyFlat", s.at)
            && engine.special.state().wandering_active == swirl
        {
            let counter = &mut self.song[usize::from(engine.active != s.role)];
            let spent = (*counter).min(h.targets.len());
            *counter -= spent;
            s.state["vodyTargets"] = json!(spent);
        }
        true
    }
    pub fn after(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &Attack) {
        let s = &h.data;
        let c = &p.rotation.characters[s.role];
        let at = Position {
            step: s.at.step + 1,
            ..s.at
        };
        match &*c.name {
            "Skirk" => self.skirk.after(p, h),
            "Escoffier" if c.talent2() && matches!(&*s.category, "skill" | "burst") => {
                p.window(s.role, "escoffier.a4", at, Time::ms(12000));
            }
            "Vodyanitsa" if matches!(s.index, 8 | 9) => {
                p.window(s.role, "vodyanitsa.skill.resistance", at, Time::ms(6000));
                if c.constellation >= 2 && s.index == 9 {
                    p.window(s.role, "vodyanitsa.c2", at, Time::ms(5000));
                }
            }
            _ => {}
        }
        if self.parfait_left > 0
            && s.role == engine.active
            && matches!(&*s.category, "normal" | "charged" | "plunge")
            && s.at.time < self.parfait_until
            && s.at.time >= self.parfait_ready
        {
            self.parfait_left -= 1;
            self.parfait_ready = s.at.time + Time::ms(500);
            let origin = p.roots.iter().find(|r| r.id() == s.action).unwrap();
            let mut hit = Attack::new(
                origin,
                format!("{}/escoffier.c6", s.part),
                Time::default(),
                8,
                "skill",
                Element::Cryo,
            )
            .attachment(grouped("escoffier.skill", 6, 1500))
            .at(Position {
                root: s.at.root + 1,
                ..s.at
            });
            hit.data.state["ratio"] = json!(5);
            hit.data.role = p.role("Escoffier").unwrap();
            p.hit(hit);
        }
    }
    pub fn event(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, event: &Event) {
        self.mona.event(p, engine, event);
    }
}
