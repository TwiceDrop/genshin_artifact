use super::{mona, BubbleTrigger};
use super::{
    Action, ActionKind, Application, Contact, Element, Encounter, EndHit, Event, EventKind,
    HitStatus, Icd, Outcome, Position, Replay, Target, ThawReason, Time,
};
use crate::special::{Special, SpecialResources};
use std::collections::{BTreeMap, HashMap};

impl Encounter {
    /// A fresh clock per replay keeps contacts, timers and gauge state local
    /// to one set of equipped items. The caller owns the unchanged action list.
    pub fn replay(&self, actions: &[Action]) -> Result<Replay, String> {
        self.replay_with_resources(
            actions,
            SpecialResources {
                mitya: None,
                linnea: None,
            },
        )
    }

    pub fn replay_with_resources(
        &self,
        actions: &[Action],
        resources: SpecialResources,
    ) -> Result<Replay, String> {
        let last = actions.iter().map(|a| a.at.root).max().unwrap_or(0);
        self.start(actions, resources, last)?.run()
    }

    pub(crate) fn start<'a>(
        &'a self,
        actions: &'a [Action],
        resources: SpecialResources,
        last: i32,
    ) -> Result<Engine<'a>, String> {
        self.validate(actions)?;
        if resources.mitya.is_some() {
            // A beacon advances root order by ten per 1.5 s cycle.
            let steps = 1 + self.end.ticks() / Time::ms(1500).ticks();
            if 10 * steps > (i32::MAX - last - 20) as u64 {
                return Err("timeline.mitya: beacon root order would overflow".into());
            }
        }
        let mut runtime = Engine::new(self, actions);
        runtime.special = runtime.special.with_resources(resources)?;
        Ok(runtime)
    }
}

enum Work<'a> {
    Input(&'a Action),
    BubbleApplication(usize),
    BubbleDeadline(usize),
    Thaw { target: usize, parent: usize },
    Impact(Box<Event>, Option<Application>),
}

#[derive(Default)]
struct Cooldown {
    until: Time,
    count: u64,
}

pub(crate) struct Engine<'a> {
    encounter: &'a Encounter,
    now: Time,
    pub(crate) active: usize,
    double_cryo: bool,
    targets: Vec<Target>,
    pub(crate) special: Special,
    mona: mona::Mona,
    icds: HashMap<(usize, String, usize), Cooldown>,
    queue: BTreeMap<(Position, String), Work<'a>>,
    // A later refresh or consumption supersedes the scheduled thaw.
    thaw_source: Vec<Option<usize>>,
    pub(crate) events: Vec<Event>,
    sources: HashMap<String, usize>,
}

fn key(action: &str, part: &str) -> String {
    // Both keys may themselves contain slashes.
    format!("{}:{}/{}:{}", action.len(), action, part.len(), part)
}

impl<'a> Engine<'a> {
    pub(crate) fn targets(&self) -> &[Target] {
        &self.targets
    }
    pub(crate) fn omen(&self, target: usize) -> f64 {
        self.mona.bonus(target, self.now)
    }
    fn new(encounter: &'a Encounter, actions: &'a [Action]) -> Self {
        let actors = encounter.actors;
        let count = encounter.freezable.len();
        let mut queue = BTreeMap::new();
        for action in actions.iter().filter(|a| a.enabled) {
            let id = key(&action.id, &action.part);
            queue.insert((action.at, id), Work::Input(action));
        }
        Self {
            encounter,
            now: Time::default(),
            active: encounter.initial_active,
            double_cryo: actors.iter().filter(|&&e| e == Element::Cryo).count() >= 2,
            targets: vec![Target::default(); count],
            special: Special::new(encounter.special, actors.to_vec(), count),
            mona: mona::Mona::new(count),
            icds: HashMap::new(),
            queue,
            thaw_source: vec![None; count],
            events: Vec::new(),
            sources: HashMap::new(),
        }
    }

    pub(crate) fn next(&self) -> Option<Position> {
        let command = self.queue.keys().next().map(|(at, _)| *at);
        command
            .into_iter()
            .chain(self.special.next_timer())
            .min()
            .filter(|at| at.time <= self.encounter.end)
    }

    /// Expanded commands share this queue with natural expiry, bubbles and
    /// projectiles. Only live commands may emit new contacts.
    pub(crate) fn command(&mut self, id: &str, name: &str, role: usize, at: Position) -> String {
        let source = key(id, "@command");
        self.emit(Event {
            id: source.clone(),
            parent: None,
            action: id.to_owned(),
            part: "@command".into(),
            at,
            role,
            active: self.active,
            targets: Vec::new(),
            kind: EventKind::Command {
                name: name.to_owned(),
            },
            special_before: None,
            before: Vec::new(),
        });
        source
    }

    pub(crate) fn contact(&mut self, action: &Action) -> Result<(), String> {
        self.input(key(&action.id, &action.part), action);
        self.take_special()
    }

    pub(crate) fn step(&mut self, at: Position) -> Result<(), String> {
        self.advance(at);
        // The special timer may have delivered a projectile, including
        // a Cryo impact that now participates in the normal event loop.
        self.take_special()?;
        if self.queue.keys().next().is_none_or(|key| key.0 != at) {
            return Ok(());
        }
        let ((_, id), task) = self.queue.pop_first().unwrap();
        match task {
            Work::Input(action) => self.input(id, action),
            Work::BubbleApplication(cast) => self.arm(cast, at),
            Work::BubbleDeadline(cast) => {
                for target in self.events[cast].targets.clone() {
                    self.pop(cast, target, at, BubbleTrigger::Timer);
                }
            }
            Work::Thaw { target, parent } => {
                if self.thaw_source[target] == Some(parent) {
                    self.thaw_source[target] = None;
                    let mut thaw = self.events[parent].child(
                        "thaw",
                        at,
                        target,
                        EventKind::Thaw(ThawReason::Natural),
                    );
                    thaw.active = self.active;
                    let cause = self.emit(thaw);
                    self.pop(cause, target, at, BubbleTrigger::Thaw);
                }
            }
            Work::Impact(mut event, app) => {
                event.active = self.active;
                self.resolve(*event, app.as_ref());
            }
        }
        self.take_special()
    }

    pub(crate) fn run(mut self) -> Result<Replay, String> {
        while let Some(at) = self.next() {
            self.step(at)?;
        }
        self.advance(Position {
            time: self.encounter.end,
            root: i32::MAX,
            order: i32::MAX,
            step: u32::MAX,
        });
        self.events.sort_by(Event::chronological);
        Ok(Replay {
            events: self.events,
            targets: self.targets,
            special: self.special.state(),
            omen: self.mona.windows,
            priority: Vec::new(),
        })
    }

    pub(crate) fn advance(&mut self, at: Position) {
        if self.now != at.time {
            for target in &mut self.targets {
                target.advance(self.now, at.time);
            }
            self.now = at.time;
        }
        self.special.before(at, &self.targets);
    }

    fn emit(&mut self, event: Event) -> usize {
        let index = self.events.len();
        self.sources.insert(event.id.clone(), index);
        self.events.push(event);
        index
    }

    fn input(&mut self, id: String, action: &Action) {
        let (kind, app) = match &action.kind {
            ActionKind::MonaBurst { talent, timing } => (
                EventKind::MonaBurst {
                    talent: *talent,
                    timing: *timing,
                },
                None,
            ),
            ActionKind::Switch => {
                self.active = action.role;
                (EventKind::Switch, None)
            }
            ActionKind::Apply {
                element,
                application,
            } => (EventKind::Apply { element: *element }, Some(application)),
            ActionKind::Hit {
                element,
                impulse,
                application,
            } => (
                EventKind::Hit {
                    element: *element,
                    impulse: *impulse,
                },
                application.as_ref(),
            ),
        };
        if let EventKind::MonaBurst { timing, .. } = kind {
            let arm = Position {
                time: self.now + mona::ARM,
                root: action.at.root + 10,
                ..action.at
            };
            let deadline = Position {
                time: arm.time + timing.delay(),
                root: action.at.root + 19,
                ..action.at
            };
            let cast = self.events.len();
            self.queue
                .insert((arm, format!("{id}/arm")), Work::BubbleApplication(cast));
            self.queue.insert(
                (deadline, format!("{id}/deadline")),
                Work::BubbleDeadline(cast),
            );
        }
        let command = key(&action.id, "@command");
        self.resolve(
            Event {
                id,
                parent: self.sources.contains_key(&command).then_some(command),
                action: action.id.clone(),
                part: action.part.clone(),
                at: action.at,
                role: action.role,
                active: self.active,
                targets: action.targets.clone(),
                kind,
                special_before: None,
                before: Vec::new(),
            },
            app,
        );
    }

    fn arm(&mut self, cast: usize, at: Position) {
        let source = &self.events[cast];
        let EventKind::MonaBurst { talent, timing } = source.kind else {
            unreachable!()
        };
        let arm = Event {
            id: format!("{}/arm", source.id),
            parent: Some(source.id.clone()),
            action: source.action.clone(),
            part: source.part.clone(),
            at,
            role: source.role,
            active: self.active,
            targets: source.targets.clone(),
            special_before: None,
            before: Vec::new(),
            kind: EventKind::Apply {
                element: Element::Hydro,
            },
        };
        self.resolve(arm, Some(&mona::application(1.0)));
        let source = &self.events[cast];
        self.mona
            .arm(cast, &source.id, &source.targets, self.now, talent, timing);
    }

    fn pop(&mut self, cause: usize, target: usize, at: Position, reason: BubbleTrigger) {
        let deadline = (reason == BubbleTrigger::Timer).then_some(cause);
        let Some(cast) = self.mona.pop(target, self.now, deadline) else {
            return;
        };
        let owner = &self.events[cast];
        let mut pop = owner.child(
            "pop",
            Position {
                step: at.step + 1,
                ..at
            },
            target,
            EventKind::BubblePopped { reason },
        );
        pop.parent = Some(self.events[cause].id.clone());
        pop.active = self.active;
        let impact_at = Position {
            time: self.now + Time::frames(1),
            root: owner.at.root + 20,
            ..owner.at
        };
        let hit = pop.child("impact", impact_at, target, EventKind::MonaBubble);
        self.emit(pop);
        self.queue.insert(
            (impact_at, hit.id.clone()),
            Work::Impact(Box::new(hit), Some(mona::application(2.0))),
        );
    }

    pub(crate) fn take_special(&mut self) -> Result<(), String> {
        for record in self.special.drain_events() {
            let Some(&index) = self.sources.get(&record.parent) else {
                return Err(format!(
                    "timeline.special[{}]: missing cause {}",
                    record.id, record.parent
                ));
            };
            let parent = &self.events[index];
            let hit = record.hit_element();
            let app = record
                .application()
                .map(|(_, gauge)| Application { gauge, icd: None });
            let event = Event {
                action: parent.action.clone(),
                part: parent.part.clone(),
                id: record.id,
                parent: Some(record.parent),
                at: record.at,
                role: record.role,
                active: self.active,
                targets: record.targets,
                kind: EventKind::Special(record.kind),
                special_before: None,
                before: Vec::new(),
            };
            if hit.is_some() {
                self.queue.insert(
                    (event.at, event.id.clone()),
                    Work::Impact(Box::new(event), app),
                );
            } else {
                self.emit(event);
            }
        }
        Ok(())
    }

    fn resolve(&mut self, mut event: Event, app: Option<&Application>) {
        let hit = event.hit_element();
        if hit.is_some() {
            if event.at.time == self.encounter.end && self.encounter.end_hit == EndHit::Exclude {
                return;
            }
            let state = self.special.state();
            event.special_before = Some(state);
            for &target in &event.targets {
                let aura = self.targets[target];
                let cryo = aura.cryo_affected();
                event.before.push(HitStatus {
                    target,
                    aura,
                    physical_res_minus: state.physical_res_minus,
                    pyro_electro_res_minus: 0.0,
                    omen_bonus: self.mona.bonus(target, self.now),
                    resonance_crit: if self.double_cryo && cryo { 0.15 } else { 0.0 },
                    blizzard_crit: if self.encounter.blizzard_strayer[event.role] && cryo {
                        if aura.frozen.amount > 0.0 {
                            0.4
                        } else {
                            0.2
                        }
                    } else {
                        0.0
                    },
                });
            }
        }
        let element = match event.kind {
            EventKind::Apply { element } => Some(element),
            _ => hit,
        };
        if let (Some(element), Some(app)) = (element, app) {
            for &target in &event.targets {
                self.apply(&event, target, element, app);
            }
        }
        let has_impulse =
            hit.is_some() && !matches!(event.kind, EventKind::Hit { impulse: false, .. });
        let at = event.at;
        let index = self.emit(event);
        if has_impulse {
            for i in 0..self.events[index].targets.len() {
                let target = self.events[index].targets[i];
                if self.targets[target].frozen.amount == 0.0 {
                    self.pop(index, target, at, BubbleTrigger::Impulse);
                }
            }
        }
    }

    fn passes(&mut self, role: usize, target: usize, rule: &Icd) -> bool {
        let clock = self
            .icds
            .entry((role, rule.group.clone(), target))
            .or_default();
        if self.now >= clock.until {
            clock.until = self.now + rule.interval;
            clock.count = 0;
        }
        let pass = clock.count.is_multiple_of(u64::from(rule.hits));
        clock.count += 1;
        pass
    }

    fn apply(&mut self, source: &Event, target: usize, element: Element, app: &Application) {
        let accepted = app
            .icd
            .as_ref()
            .is_none_or(|rule| self.passes(source.role, target, rule));
        let frozen_before = self.targets[target].frozen.amount;
        let mut result = Outcome::default();
        if accepted {
            let contact = Contact {
                id: source.id.clone(),
                at: source.at,
                role: source.role,
                target,
                element,
                gauge: app.gauge,
            };
            let state = &mut self.targets[target];
            result = state.apply(
                &contact,
                self.encounter.freezable[target],
                self.encounter.special.conduct,
            );
            self.special.on_application(&contact, result, state);
        }
        let after = self.targets[target];
        let at = |step| Position {
            step: source.at.step + step,
            ..source.at
        };
        let application = source.child(
            "apply",
            at(1),
            target,
            EventKind::Application {
                element,
                gauge: app.gauge,
                accepted,
                result,
                after,
            },
        );
        let parent = self.emit(application);
        if result.froze {
            self.emit(self.events[parent].child("freeze", at(5), target, EventKind::Frozen));
        }
        if frozen_before == after.frozen.amount {
            return;
        }
        self.thaw_source[target] = None;
        if after.frozen.amount == 0.0 {
            let cause = self.emit(self.events[parent].child(
                "thaw",
                at(2),
                target,
                EventKind::Thaw(ThawReason::Reaction),
            ));
            self.pop(cause, target, at(2), BubbleTrigger::Thaw);
        } else if let Some(frames) = after
            .frozen
            .thaw_in(self.encounter.end.frame() - self.now.frame())
        {
            let time = Time::frames(self.now.frame() + frames);
            let expiry = Position {
                time,
                root: i32::MIN,
                order: 0,
                step: 1,
            };
            self.thaw_source[target] = Some(parent);
            self.queue.insert(
                (expiry, format!("thaw/{target}")),
                Work::Thaw { target, parent },
            );
        }
    }
}
