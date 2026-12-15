mod anastasya;
mod danica;
mod diona;
mod traveler;

use super::runtime::{app, grouped, Attack, Plan, Task};
use super::Segment;
use crate::special::SpecialKind;
use crate::timeline::{Element, Engine, EventKind, ManualReaction, Position};

fn after(at: Position) -> Position {
    Position {
        step: at.step + 1,
        ..at
    }
}
fn bow(id: &str) -> (&'static str, usize) {
    if id == "aimed" {
        ("charged", 5)
    } else {
        super::freeze::normal(id, 6)
    }
}
fn mode(engine: &Engine<'_>) -> usize {
    let s = engine.special.state();
    if s.radiance {
        1
    } else if s.swirl_radiance {
        2
    } else {
        0
    }
}
fn model(mode: usize) -> Option<String> {
    match mode {
        1 => Some("direct.stellarConduct".into()),
        2 => Some("direct.stellarSwirl".into()),
        _ => None,
    }
}
fn conduct(s: &Segment) -> bool {
    matches!(
        s.model.as_deref(),
        Some("reaction.stellarConduct" | "direct.stellarConduct")
    )
}
fn traveler(name: &str) -> bool {
    matches!(name, "AetherCryo" | "LumineCryo")
}

pub(super) enum Timer {
    Visit(usize),
    Crystal(usize, u64),
    Charged(usize, usize, bool),
    Javelin(usize),
    Guard(usize, bool),
    DanicaBurst(usize, usize, bool),
    Finish(usize),
    Anastasya(usize, anastasya::Tick),
}

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    if p.rotation.characters[p.roots[i].role].name == "Diona" {
        diona::seed(p, i);
    }
}

#[derive(Default)]
pub(super) struct State {
    diona: diona::Diona,
    danica: danica::Danica,
    anastasya: anastasya::Anastasya,
    travelers: [traveler::Traveler; 4],
}

impl State {
    pub fn switch(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize, at: Position) {
        self.danica.switch(p, engine.active, i, at);
        self.anastasya.switch(p, engine, i, at);
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, i: usize) {
        let role = p.roots[i].role;
        match &*p.rotation.characters[role].name {
            "Danica" => self.danica.cast(p, engine, i),
            "Anastasya" => self.anastasya.cast(p, engine, i),
            "Diona" => self.diona.cast(p, i),
            name if traveler(name) => self.travelers[role].cast(p, i),
            _ => {}
        }
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, at: Position, t: Timer) {
        match t {
            Timer::Visit(i) => self.diona.visit(p, engine, i, at),
            Timer::Crystal(i, n) => self.travelers[p.roots[i].role].crystal(p, engine, i, at, n),
            Timer::Charged(i, n, special) => {
                self.travelers[p.roots[i].role].charged(p, engine, i, at, n, special)
            }
            Timer::Javelin(i) => self.travelers[p.roots[i].role].javelin(p, engine, i, at),
            Timer::Guard(i, opening) => self.danica.guard(p, i, at, opening),
            Timer::DanicaBurst(i, stage, radiance) => self.danica.burst(p, i, at, stage, radiance),
            Timer::Finish(i) => self.danica.finish(p, i, at),
            Timer::Anastasya(i, t) => self.anastasya.timer(p, engine, i, at, t),
        }
    }
    pub fn before(&mut self, p: &Plan<'_>, engine: &Engine<'_>, h: &mut Attack) {
        let role = h.data.role;
        match &*p.rotation.characters[role].name {
            name if traveler(name) => self.travelers[role].before(p, engine, h),
            "Diona" => h.data.params = serde_json::json!({"Diona":{"hp_below_50":false}}),
            _ => {}
        }
        self.danica.before(p, engine, h);
        self.anastasya.before(p, h);
    }
    pub fn after(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &Attack, first: usize) {
        let s = &h.data;
        let natural = engine.events[first..].iter().any(|e| {
            matches!(
                e.kind,
                EventKind::Special(SpecialKind::StellarConduct | SpecialKind::StellarSwirl { .. })
            )
        });
        let manual = p.rotation.selections.iter().any(|a| {
            a.action == s.action
                && a.part == s.part
                && a.reactions.iter().any(|r| {
                    matches!(
                        r,
                        ManualReaction::Superconduct | ManualReaction::Swirl(Element::Cryo)
                    )
                })
        });
        if natural || manual {
            self.diona.coordinate(p, s);
        }
        if natural
            || conduct(s)
            || matches!(
                s.model.as_deref(),
                Some("direct.stellarSwirl" | "reaction.stellarSwirl")
            )
        {
            self.anastasya.stellar(p, s.at);
            for role in 0..4 {
                if traveler(&p.rotation.characters[role].name) {
                    self.travelers[role].stellar(p, role, s.role, s.at);
                }
            }
        }
        self.danica.after(p, engine, h);
        if traveler(&p.rotation.characters[s.role].name) {
            self.travelers[s.role].after(p, engine, h);
        }
    }
}
