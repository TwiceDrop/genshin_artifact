use super::{History, Queue, Task};
use crate::{
    rotation::{Compiled, Heal, Rotation, Segment},
    timeline::{EventKind, Position, Time},
};

pub(super) struct Talisman {
    role: usize,
    expires: Vec<Time>,
    ready: Vec<Time>,
    talent_ready: Time,
}

impl Talisman {
    pub fn new<'a>(
        role: usize,
        rotation: &Rotation,
        compiled: &'a Compiled,
        q: &mut Queue<'a>,
    ) -> Self {
        for e in &compiled.replay.events {
            if e.role == role && matches!(&e.kind,EventKind::Command{name} if name=="burst") {
                let at = Position {
                    time: e.at.time + Time::frames(40),
                    root: e.at.root + 10,
                    ..e.at
                };
                q.entry(at).or_default().push(Task::Talisman);
            }
        }
        for s in &compiled.segments {
            q.entry(s.at).or_default().push(Task::Contact(s));
        }
        let targets = rotation.freezable.len();
        Self {
            role,
            expires: vec![Time::default(); targets],
            ready: vec![Time::default(); targets],
            talent_ready: Time::default(),
        }
    }

    pub fn cast(&mut self, at: Position) {
        self.expires.fill(at.time + Time::ms(15000));
    }

    pub fn on_hit(
        &mut self,
        s: &Segment,
        plan: &super::Plan<'_>,
        q: &mut Queue<'_>,
        history: &mut History,
        bits: &[bool],
    ) {
        let member = &plan.team.rotation.characters[self.role];
        let slot = &plan.team.rotation.axis.members[self.role].slot;
        let team = || vec![0, 1, 2, 3];
        let mut heal = |name: &str, step, recipients| {
            let at = Position {
                step: s.at.step + step,
                ..s.at
            };
            q.entry(at).or_default().push(Task::Followup(Heal {
                at,
                role: self.role,
                healing: name.into(),
                recipients,
                action: s.action.clone(),
            }));
        };
        if s.role == self.role && matches!(s.category.as_str(), "normal" | "charged") {
            if plan.compiled.covered("qiqi.herald", s.at) {
                heal("qiqi.attack", 1, team());
            }
            if member.talent2() {
                let radiance = plan.compiled.special_at(s.at).is_some_and(|st| st.radiance);
                for &target in &s.targets {
                    let end = s.at.time + Time::ms(6000);
                    if self.talent_ready > s.at.time || self.expires[target] >= end {
                        continue;
                    }
                    let won = radiance
                        || history.roll(bits, 0.5, || {
                            format!("health.qiqi.a4/{slot}/{}/{}/{target}", s.action, s.part)
                        });
                    if won {
                        self.talent_ready =
                            s.at.time + Time::ms(if radiance { 15000 } else { 30000 });
                        self.expires[target] = end;
                    }
                }
            }
        }
        for (j, &target) in s.targets.iter().enumerate() {
            if self.expires[target] <= s.at.time || self.ready[target] > s.at.time {
                continue;
            }
            self.ready[target] = s.at.time + Time::ms(1000);
            let step = 2 + 2 * j as u32;
            heal("qiqi.talisman", step, vec![s.role]);
            if member.constellation >= 4 {
                heal("qiqi.c4", step + 1, team());
            }
        }
    }
}

pub(super) fn snapshot(h: &Heal, compiled: &Compiled) -> Option<Position> {
    if !matches!(h.healing.as_str(), "qiqi.periodic" | "qiqi.attack") {
        return None;
    }
    let w = compiled
        .windows
        .iter()
        .rev()
        .find(|w| w.key == "qiqi.herald" && w.covers(h.at))?;
    let at = Position {
        time: w.start.time + Time::frames(32),
        root: w.start.root + 19,
        order: 0,
        step: 0,
    };
    (at <= h.at).then_some(at)
}
