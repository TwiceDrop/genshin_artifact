use crate::{
    panel::{Panel, Stat::*},
    rotation::Compiled,
    timeline::{Element, EventKind, ManualEffect, Position, Time},
};

const SPAN: Time = Time::ms(15000);

pub(super) struct Geo {
    active: bool,
    crystals: Vec<Position>,
    strikes: Vec<Vec<Position>>,
}

impl Geo {
    pub fn new(compiled: &Compiled, elements: &[Element; 4]) -> Self {
        let active = elements.iter().filter(|&&e| e == Element::Geo).count() >= 2;
        let mut state = Self {
            active,
            crystals: Vec::new(),
            strikes: vec![Vec::new(); compiled.replay.targets.len()],
        };
        if active {
            for e in &compiled.replay.events {
                if matches!(
                    e.kind,
                    EventKind::Manual {
                        effect: ManualEffect::Pickup(_),
                        ..
                    }
                ) {
                    state.crystals.push(e.at);
                }
                if e.is_character_hit() && e.active == e.role && state.shield(compiled, e.at) {
                    for &target in &e.targets {
                        state.strikes[target].push(e.at);
                    }
                }
            }
        }
        state
    }
    fn shield(&self, compiled: &Compiled, at: Position) -> bool {
        [
            "引力干涉·护盾",
            "diona.shield",
            "danica.shield",
            "valeriy.shield",
        ]
        .iter()
        .any(|key| compiled.covered(key, at))
            || self
                .crystals
                .iter()
                .rev()
                .any(|&p| p < at && at.time < p.time + SPAN)
    }
    pub fn panels(&self, compiled: &Compiled, p: &mut [Panel; 4], at: Position) {
        if !self.active {
            return;
        }
        for panel in &mut *p {
            panel.add("Geo resonance", ShieldStrength, 0.15);
        }
        if self.shield(compiled, at) {
            p[compiled.active_at(at)].add("Geo resonance", BonusBase, 0.15);
        }
    }
    pub fn shred(&self, target: usize, at: Position) -> f64 {
        if self.strikes[target]
            .iter()
            .rev()
            .any(|&p| p < at && at.time < p.time + SPAN)
        {
            0.2
        } else {
            0.
        }
    }
}
