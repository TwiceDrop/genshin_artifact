use super::{app, grouped, Attack, Plan, Task, Timer};
use crate::rotation::axis::clock;
use crate::timeline::{
    Action, ActionKind, BubbleTiming, Element, Engine, Event, EventKind, Position, Time,
};
use serde_json::json;
use std::collections::HashMap;

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    if r.is_cast("skill") {
        let first = if r.name() == "skill.hold" { 101 } else { 86 };
        let next = p.recast(i, "skill");
        p.completions[i] = r.at.time;
        for (j, d) in [0, 59, 118, 177, 243].into_iter().enumerate() {
            let mut h = Attack::new(
                r,
                format!("phantom/{j}"),
                Time::frames(first + d),
                if j == 4 { 9 } else { 8 },
                "skill",
                Element::Hydro,
            );
            if next.is_some_and(|at| h.data.at >= at) {
                break;
            }
            h.data.snapshot = Some(r.at);
            p.completions[i] = h.data.at.time;
            p.hit(h.attachment(if j == 4 {
                app(1.0)
            } else {
                grouped("mona.skill", 3, 2500)
            }));
        }
    } else if !r.is_cast("burst") {
        let (category, index) = super::normal(r.name(), 4);
        let application = match category {
            "normal" => grouped("mona.normal", 3, 2500),
            "charged" => app(1.0),
            _ => grouped("mona.plunge", 1, 500),
        };
        p.hit(
            Attack::new(
                r,
                r.name(),
                Time::default(),
                index,
                category,
                Element::Hydro,
            )
            .attachment(application),
        );
        if r.name() == "charged" && p.rotation.characters[r.role].constellation >= 2 {
            p.window(r.role, "monaC2", r.at, Time::ms(12000));
        }
    }
}

#[derive(Default)]
pub(super) struct Mona {
    completions: HashMap<usize, Vec<Time>>,
    owners: HashMap<usize, usize>,
    next: Option<Time>,
    stacks: u8,
    until: Time,
}

impl Mona {
    pub fn cast(
        &mut self,
        p: &mut Plan<'_>,
        engine: &mut Engine<'_>,
        i: usize,
    ) -> Result<(), String> {
        let r = &p.roots[i];
        let timing = match r.command.param("bubbleDelayMs") {
            Some(ms) => BubbleTiming::Delay(clock(ms)?),
            None => BubbleTiming::Automatic,
        };
        let a = Action {
            id: r.id().into(),
            part: "bubble".into(),
            at: r.at,
            role: r.role,
            targets: (0..p.encounter.freezable.len()).collect(),
            enabled: true,
            kind: ActionKind::MonaBurst {
                talent: (p.rotation.characters[r.role].skill3 + 1) as u8,
                timing,
            },
        };
        self.completions
            .insert(i, vec![p.completions[i]; a.targets.len()]);
        engine.contact(&a)?;
        p.actions.push(a);
        Ok(())
    }
    fn schedule(&mut self, p: &mut Plan<'_>, t: Time, role: usize) {
        self.next = Some(t);
        p.schedule(
            Position {
                time: t,
                root: i32::MIN,
                order: 0,
                step: 0,
            },
            "mona/c6".into(),
            Task::Freeze(Timer::Mona(role)),
        );
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, t: Time, role: usize) {
        if self.next != Some(t) {
            return;
        }
        self.next = None;
        if !(0..p.encounter.freezable.len()).any(|id| engine.omen(id) > 0.0) {
            return;
        }
        if t >= self.until {
            self.stacks = 0;
        }
        if engine.active == role {
            self.stacks = (self.stacks + 1).min(3);
            self.until = t + Time::ms(8000);
        }
        self.schedule(p, t + Time::ms(1000), role);
    }
    pub fn prepare(&mut self, p: &Plan<'_>, engine: &Engine<'_>, hit: &mut Attack) {
        let s = &mut hit.data;
        let enabled = s.index == 4 && p.rotation.characters[s.role].constellation >= 6;
        let stacks = if enabled && s.at.time < self.until {
            self.stacks
        } else {
            0
        };
        if enabled {
            self.stacks = 0;
        }
        s.params = json!("NoConfig");
        s.config = json!({"Mona":{"c6_charged_stack":stacks,"c6_omen":enabled&&engine.omen(hit.targets[0])>0.0}});
    }
    fn finish(&mut self, p: &mut Plan<'_>, i: usize, target: usize, time: Time) {
        let times = self.completions.get_mut(&i).unwrap();
        times[target] = time;
        p.completions[i] = *times.iter().max().unwrap();
    }
    pub fn event(&mut self, p: &mut Plan<'_>, engine: &Engine<'_>, event: &Event) {
        if event.part != "bubble"
            || !matches!(
                &event.kind,
                EventKind::Apply { .. } | EventKind::BubblePopped { .. } | EventKind::MonaBubble
            )
        {
            return;
        }
        let i = p.roots.iter().position(|r| r.id() == event.action).unwrap();
        let r = &p.roots[i];
        match event.kind {
            EventKind::Apply { .. } => {
                for &target in &event.targets {
                    if let Some(prev) = self.owners.insert(target, i) {
                        self.finish(p, prev, target, p.roots[prev].at.time);
                    }
                }
                if p.rotation.characters[r.role].constellation >= 6 && self.next.is_none() {
                    self.schedule(p, event.at.time + Time::ms(1000), r.role);
                }
            }
            EventKind::BubblePopped { .. } => {
                let target = event.targets[0];
                self.owners.remove(&target);
                self.finish(p, i, target, event.at.time + Time::frames(1));
            }
            EventKind::MonaBubble => {
                let mut h = Attack::new(r, "bubble", Time::default(), 10, "burst", Element::Hydro)
                    .at(event.at);
                h.targets = event.targets.clone();
                self.prepare(p, engine, &mut h);
                h.data.targets = event.targets.clone();
                p.segments.push(h.data);
            }
            _ => {}
        }
    }
}
