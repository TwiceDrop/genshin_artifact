mod columbina;
mod illuga;
mod linnea;
mod zibai;

use super::runtime::{app, grouped, Attack, Plan};
use crate::special::{ImpactKind, SpecialKind};
use crate::timeline::{Element, Engine, Event, EventKind, Position, Time};
use serde_json::json;

const DIRECT: &str = "direct.lunarCrystallize";

/// Single-character coverage switches stay neutral. Team bonuses are read
/// from the provider's actual windows at each hit and projectile launch.
pub(crate) fn neutral(name: &str, actors: &[Element; 4]) -> serde_json::Value {
    let count = |element| actors.iter().filter(|&&x| x == element).count();
    match name {
        "Zibai" => {
            json!({"Zibai":{"interval_mode":false,"talent1_enabled":false,"other_geo":count(Element::Geo)-1,
            "hydro":count(Element::Hydro),"kick2_rate":0,"c1_rate":0,"c2_talent2_rate":0,"c4_rate":0,"c6_light_excess":0}})
        }
        "Illuga" => {
            json!({"Illuga":{"q_buff_active":false,"p2_buff_active":false,"full_moon":false,"team_hydro_geo_count":1}})
        }
        "Linnea" => {
            json!({"Linnea":{"talent1_enabled":false,"talent2_mode":0,"talent3_enabled":false,
            "c1_record_mooncrystallize_rate":0,"c1_record_mega_layers":0,"c2_geo_hydro_crit_damage_rate":0,
            "c2_mega_crit_damage_rate":0,"c4_mode":0,"c4_rate":0,"c6_full_moon":false}})
        }
        "Columbina" => {
            json!({"Columbina":{"p1_max_hp_stack":false,"p3_active":false,"p2_stacks":0,"lunar_domain_active":false,
            "gravity_type":3,"has_verdant_dew":false,"c2_active":false,"c4_active":false,"c6_active":false}})
        }
        _ => unreachable!("lunar role"),
    }
}

#[derive(Clone, Copy)]
pub(super) enum Tag {
    Ordinary,
    Zibai {
        phase: bool,
        initial: bool,
        c4: bool,
        excess: Option<f64>,
    },
    Hammer {
        warm: bool,
    },
    Current {
        cycle: bool,
        index: usize,
    },
    Gravity {
        cycle: bool,
        c4: bool,
    },
}
pub(super) enum Timer {
    Gravity(usize),
    Lumi(usize, linnea::Phase),
}

pub(super) struct State {
    zibai: Option<zibai::Zibai>,
    illuga: Option<illuga::Illuga>,
    linnea: Option<linnea::Linnea>,
    columbina: Option<columbina::Columbina>,
    double: bool,
    full: bool,
}

fn basics(p: &mut Plan<'_>, i: usize, who: &str) {
    use Element::*;
    let root = &p.roots[i];
    let id = root.name();
    let normal = if who == "Columbina" { Hydro } else { Physical };
    let (category, index, frames, element): (&str, usize, &[u64], Element) = match (who, id) {
        ("Columbina", "normal.1") => ("normal", 0, &[23], Hydro),
        ("Columbina", "normal.2") => ("normal", 1, &[20], Hydro),
        ("Columbina", "normal.3") => ("normal", 2, &[41], Hydro),
        ("Columbina", "charged") => ("charged", 3, &[72], Hydro),
        ("Linnea", "normal.1") => ("normal", 0, &[25], Physical),
        ("Linnea", "normal.2") => ("normal", 1, &[22], Physical),
        ("Linnea", "normal.3") => ("normal", 2, &[57], Physical),
        ("Linnea", "aimed") => ("charged", 3, &[25], Physical),
        ("Linnea", "charged") => ("charged", 4, &[96], Geo),
        ("Illuga", "normal.1") => ("normal", 0, &[13], Physical),
        ("Illuga", "normal.2") => ("normal", 1, &[16], Physical),
        ("Illuga", "normal.3") => ("normal", 2, &[20, 32], Physical),
        ("Illuga", "normal.4") => ("normal", 3, &[43], Physical),
        ("Illuga", "charged") => ("charged", 4, &[23], Physical),
        (_, "plunge.collision") => ("plunge", 5, &[0], normal),
        (_, "plunge.low") => ("plunge", 6, &[0], normal),
        (_, "plunge") => ("plunge", 7, &[0], normal),
        _ => unreachable!(),
    };
    for (part, &frame) in frames.iter().enumerate() {
        let mut hit = Attack::new(
            root,
            format!("{id}/{part}"),
            Time::frames(frame),
            index,
            category,
            element,
        );
        if element != Physical {
            hit = hit.attachment(if category == "normal" {
                grouped("columbina.normal", 3, 2500)
            } else {
                app(1.0)
            });
        }
        p.hit(hit);
    }
}

pub(super) fn seed(p: &mut Plan<'_>, i: usize) -> Result<(), String> {
    let r = &p.roots[i];
    let who = &*p.rotation.characters[r.role].name;
    match who {
        "Zibai" => {}
        _ if !(r.is_cast("skill") || r.is_cast("burst")) => basics(p, i, who),
        "Columbina" => columbina::seed(p, i),
        "Linnea" => linnea::seed(p, i),
        "Illuga" => {
            let (index, delay, category) = match r.name() {
                "burst" => (10, 700, "burst"),
                "skill.hold" => (9, 600, "skill"),
                _ => (8, 0, "skill"),
            };
            p.hit(
                Attack::new(r, r.name(), Time::ms(delay), index, category, Element::Geo)
                    .attachment(app(1.0)),
            );
        }
        _ => {
            return Err(format!(
                "rotation.{}: unknown lunar command {}",
                r.id(),
                r.name()
            ))
        }
    }
    Ok(())
}
impl State {
    pub fn new(p: &mut Plan<'_>) -> Self {
        let party = &p.rotation.characters;
        let role = |name: &str| party.iter().position(|c| c.name == name);
        let full = party
            .iter()
            .filter(|c| super::catalog()[&c.name].moonsign)
            .count()
            >= 2;
        Self {
            zibai: role("Zibai").map(|i| zibai::Zibai::new(p, i, full)),
            illuga: role("Illuga").map(illuga::Illuga::new),
            linnea: role("Linnea").map(|i| linnea::Linnea::new(p, i)),
            columbina: role("Columbina").map(|i| columbina::Columbina::new(p, i)),
            full,
            double: full && role("Columbina").is_some_and(|i| party[i].talent2()),
        }
    }
    pub fn prepare(&self, p: &Plan<'_>, engine: &mut Engine<'_>, at: Position) {
        engine
            .special
            .set_domain_double(self.double && p.covered("月之领域", at));
    }
    pub fn leave(&mut self, p: &mut Plan<'_>, from: usize, to: usize, at: Position) {
        if let Some(z) = &mut self.zibai {
            z.leave(p, from, to, at);
        }
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, engine: &mut Engine<'_>, i: usize) {
        match &*p.rotation.characters[p.roots[i].role].name {
            "Zibai" => self.zibai.as_mut().unwrap().cast(p, i),
            "Linnea" => self.linnea.as_mut().unwrap().cast(p, engine, i),
            _ => {}
        }
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, engine: &mut Engine<'_>, at: Position, t: Timer) {
        match t {
            Timer::Gravity(i) => self.columbina.as_mut().unwrap().timer(p, at, i),
            Timer::Lumi(i, phase) => self.linnea.as_mut().unwrap().timer(
                p,
                at,
                i,
                phase,
                engine.special.state().moon_cages,
            ),
        }
    }
    pub fn before_hit(
        &mut self,
        p: &mut Plan<'_>,
        engine: &mut Engine<'_>,
        hit: &mut Attack,
    ) -> bool {
        if let Some(c) = &mut self.columbina {
            if !c.before(p, hit) {
                return false;
            }
        }
        if let Some(l) = &self.linnea {
            if !l.before(p, hit) {
                return false;
            }
            if hit.data.model.as_deref() == Some(DIRECT)
                && p.rotation.characters[l.role].constellation >= 1
            {
                let mega = matches!(hit.tag, Tag::Hammer { .. }) && hit.data.index == 10;
                hit.data.catalog_ratio = hit
                    .targets
                    .iter()
                    .map(|_| engine.special.spend_lunar_direct(mega))
                    .collect();
            }
        }
        if let Some(q) = &mut self.illuga {
            q.before(p, engine.active, hit);
        }
        if p.rotation.characters[hit.data.role].name == "Zibai" {
            self.zibai
                .as_ref()
                .unwrap()
                .before(p, hit, engine.special.state().selenic_descent);
        }
        if hit.data.model.as_deref() == Some(DIRECT) {
            hit.data.state["lunarStat"] = json!(if p.rotation.characters[hit.data.role].name
                == "Columbina"
            {
                "hp"
            } else {
                "def"
            });
        }
        true
    }
    pub fn on_hit(&mut self, p: &mut Plan<'_>, engine: &mut Engine<'_>, h: &Attack, first: usize) {
        if let Some(c) = &mut self.columbina {
            c.hit(p, h);
        }
        let c = &p.rotation.characters[h.data.role];
        match &*c.name {
            "Illuga" => self
                .illuga
                .as_mut()
                .unwrap()
                .hit(p, h, engine.special.state().moon_cages),
            "Zibai" => self.zibai.as_mut().unwrap().hit(h),
            "Linnea" if h.data.index == 10 && c.constellation >= 2 && self.full => {
                self.linnea.as_ref().unwrap().impact(p, engine, first)
            }
            _ => {}
        }
    }
    pub fn on_event(&mut self, p: &mut Plan<'_>, e: &Event) {
        match &e.kind {
            EventKind::Special(SpecialKind::LunarCrystallize { .. }) => {
                if let Some(z) = &mut self.zibai {
                    z.reaction(e.at.time);
                }
                if let Some(q) = &mut self.illuga {
                    q.reaction(e.at.time);
                }
                if let Some(c) = &mut self.columbina {
                    c.reaction(p, e.at);
                }
            }
            EventKind::Special(SpecialKind::Harmony { .. }) => {
                if let Some(l) = &self.linnea {
                    l.harmony(p, e);
                }
            }
            EventKind::Special(SpecialKind::Hit(hit)) if hit.kind == ImpactKind::Harmony => {
                if let Some(c) = &mut self.columbina {
                    c.charge(p, e.at);
                }
            }
            _ => {}
        }
    }
}
