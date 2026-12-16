mod mitya;
mod odette;
mod sandrone;
mod support;
mod valeriy;
mod yae;

use super::runtime::{app, grouped, Attack, Plan, Task};
use crate::special::{ImpactKind, SpecialKind};
use crate::timeline::{Engine, Event, EventKind, ManualReaction, Position, Time};
use serde_json::{json, Value};

pub(crate) fn neutral(c: &crate::input::Character) -> Value {
    match &*c.name {
        "Mitya" => {
            json!({"Mitya":{"core_mode":2,"beacons":1,"crit_stacks":0,"on_field":false,"polestar":false,"field_hits":0}})
        }
        "Valeriy" => {
            json!({"Valeriy":{"radiance":false,"directive":false,"momentum":0,"shield_overflow":0,
                "c2_active":false,"c6_active":false,"on_field":false}})
        }
        "Sandrone" => {
            json!({"Sandrone":{"stellar_base_active":false,"em_conversion_active":c.talent2(),"c1_team_stellar":false,"c6_elevate_active":false}})
        }
        "Odette" => {
            json!({"Odette":{"radiance_mode":0,"marvelous_splendor_stacks":0,"snow_swan_dream":false,"solo_dance_double":false}})
        }
        "Qiqi" => json!({"Qiqi":{"stellar_conduct_state":false}}),
        "Alyosha" => json!({"Alyosha":{"hunter_precision_stacks":0,"stellar_conduct_state":false}}),
        "YaeMiko" => json!({"YaeMiko":{"stellar_conduct_state":false,"sakura_level":0}}),
        _ => unreachable!("stellar role"),
    }
}

const CONDUCT: &str = "reaction.stellarConduct";
const SWIRL: &str = "direct.stellarSwirl";
fn after(at: Position) -> Position {
    Position {
        step: at.step + 1,
        ..at
    }
}

pub(super) enum Timer {
    Power(usize, sandrone::Tick),
    Odette(usize, odette::Tick),
    Sakura(usize, Option<usize>),
    Mark(usize, String, Vec<usize>, bool),
    Barrage(usize, u64),
    Mitya(usize, mitya::Tick),
}

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    match &*p.rotation.characters[r.role].name {
        "Alyosha" => support::alyosha(p, i),
        "Qiqi" => support::qiqi(p, i),
        "YaeMiko" => yae::seed(p, i),
        "Mitya" => mitya::seed(p, i),
        "Sandrone" if r.name() == "charged" => {}
        "Sandrone" | "Odette" if !(r.is_cast("skill") || r.is_cast("burst")) => {
            support::basic(p, i)
        }
        _ => {}
    }
}

#[derive(Default)]
pub(super) struct State {
    power: sandrone::Sandrone,
    yae: yae::Yae,
    odette: odette::Odette,
    support: support::Support,
    mitya: mitya::Mitya,
    valeriy: valeriy::Valeriy,
}

impl State {
    pub fn advance(&mut self, p: &mut Plan<'_>, at: Position, active: usize) {
        self.power.advance(p, at, active);
    }
    pub fn leave(&mut self, p: &mut Plan<'_>, from: usize, to: usize, at: Position) {
        self.power.leave(p, from, to, at);
        if from != to && p.rotation.characters[from].name == "Mitya" {
            self.mitya.interrupt(p, at);
        }
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, engine: &mut Engine<'_>, i: usize, key: &str) {
        match &*p.rotation.characters[p.roots[i].role].name {
            "Mitya" => self.mitya.cast(p, engine, i, key),
            "Valeriy" => self.valeriy.cast(p, i),
            "Odette" => self.odette.cast(p, engine, i),
            "Sandrone" => self.power.cast(p, engine, i),
            "YaeMiko" => self.yae.cast(p, i),
            "Qiqi" => self.support.cast(p, engine, i),
            _ => {}
        }
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, engine: &mut Engine<'_>, at: Position, timer: Timer) {
        match timer {
            Timer::Barrage(i, n) => self.valeriy.barrage(p, i, n, at),
            Timer::Mitya(i, tick) => self.mitya.timer(p, engine, i, at, tick),
            Timer::Sakura(i, shot) => self.yae.timer(p, engine, i, at, shot),
            Timer::Odette(i, tick) => self.odette.timer(p, engine.active, at, i, tick),
            Timer::Power(i, tick) => self.power.timer(p, engine, at, i, tick),
            Timer::Mark(role, action, targets, apply) => {
                self.support.marks(p, at, role, action, targets, apply)
            }
        }
    }
    pub fn before(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &mut Attack) {
        self.odette.before(p, h);
        self.valeriy.before(engine, h);
        self.support.prepare(p, engine.active, h);
        let c = &p.rotation.characters[h.data.role];
        if matches!(
            c.name.as_str(),
            "YaeMiko" | "Mitya" | "Sandrone" | "Alyosha" | "Qiqi" | "Valeriy" | "Odette"
        ) {
            h.data.params = neutral(c);
        }
        match &*c.name {
            "YaeMiko" => self.yae.prepare(h),
            "Sandrone" => self.power.prepare(h),
            _ => {}
        }
    }
    pub fn after(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, h: &Attack, first: usize) {
        self.odette.after(p, engine, h);
        self.valeriy.after(p, engine.active, h);
        self.support.after(p, engine.active, h);
        let s = &h.data;
        match &*p.rotation.characters[s.role].name {
            "YaeMiko" => self.yae.after(p, h),
            "Sandrone" => self.power.after(p, engine, h),
            _ => {}
        }
        let selected = p
            .rotation
            .selections
            .iter()
            .find(|a| a.action == s.action && a.part == s.part);
        let actual = &engine.events[first..];
        let conduct = actual
            .iter()
            .any(|e| matches!(e.kind, EventKind::Special(SpecialKind::StellarConduct)));
        if conduct || selected.is_some_and(|a| a.reactions.contains(&ManualReaction::Superconduct))
        {
            self.yae.reaction(p, s.at, s.role);
        }
        if engine.active == s.role
            && p.covered("qiqi.herald", s.at)
            && (selected.is_some_and(|a| !a.reactions.is_empty())
                || actual.iter().any(|e| {
                    matches!(
                        e.kind,
                        EventKind::Frozen
                            | EventKind::Special(
                                SpecialKind::StellarConduct
                                    | SpecialKind::StellarSwirl { .. }
                                    | SpecialKind::LunarCrystallize { .. }
                            )
                    )
                }))
        {
            if let Some(q) = p
                .role("Qiqi")
                .filter(|&q| p.rotation.characters[q].talent1())
            {
                p.window(
                    q,
                    &format!("qiqi.incoming/{}", s.role),
                    after(s.at),
                    Time::ms(8000),
                );
            }
        }
    }
    pub fn event(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, e: &Event) {
        self.mitya.event(p, e);
        if matches!(&e.kind,EventKind::Special(SpecialKind::Hit(h)) if h.kind!=ImpactKind::Harmony)
        {
            self.odette.wind(p, engine, e);
        }
    }
}
