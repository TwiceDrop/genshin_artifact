mod faruzan;
mod sucrose;
mod vesna;

use super::runtime::{app, grouped, Attack, Plan, Task};
use crate::timeline::{Engine, Event, Position};

fn after(at: Position) -> Position {
    Position {
        step: at.step + 1,
        ..at
    }
}

pub(super) enum Timer {
    Exit(usize, bool),
    Pinion(usize, u8),
    Benefit(usize, u64),
    Pulse(usize),
    Sucrose(usize, u64),
}

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    if p.rotation.characters[p.roots[i].role].name == "Sucrose" {
        sucrose::seed(p, i);
    }
}

#[derive(Default)]
pub(super) struct State {
    vesna: vesna::Vesna,
    faruzan: faruzan::Faruzan,
    sucrose: sucrose::Sucrose,
}

impl State {
    pub fn leave(&mut self, p: &mut Plan<'_>, from: usize, i: usize, at: Position) {
        if p.rotation.characters[from].name == "Vesna" && from != p.roots[i].role {
            self.vesna.exit(p, i, at, false, true);
        }
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        match &*p.rotation.characters[p.roots[i].role].name {
            "Vesna" => self.vesna.cast(p, i),
            "Faruzan" => self.faruzan.cast(p, i),
            "Sucrose" => self.sucrose.cast(p, i),
            _ => {}
        }
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, at: Position, t: Timer) {
        match t {
            Timer::Exit(i, expire) => self.vesna.exit(p, i, at, expire, false),
            Timer::Pinion(i, count) => self.vesna.pinion(p, i, at, count),
            Timer::Benefit(i, duration) => self.faruzan.timer(p, i, at, Some(duration)),
            Timer::Pulse(i) => self.faruzan.timer(p, i, at, None),
            Timer::Sucrose(i, n) => self.sucrose.pulse(p, engine, i, at, n),
        }
    }
    pub fn before(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &mut Attack) {
        match &*p.rotation.characters[h.data.role].name {
            "Vesna" => self.vesna.before(p, engine, h),
            "Sucrose" => h.data.params = serde_json::json!("NoConfig"),
            _ => {}
        }
        self.faruzan.before(p, h);
    }
    pub fn after(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &Attack) {
        self.faruzan.hit(p, engine.active, h);
        if p.rotation.characters[h.data.role].name == "Sucrose" {
            self.sucrose.hit(p, h);
        }
    }
    pub fn event(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, e: &Event) {
        self.sucrose.event(p, engine, e);
        self.faruzan.special(p, engine, e);
    }
}
