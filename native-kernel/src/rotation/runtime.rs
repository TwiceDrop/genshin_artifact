use super::axis::Root;
use super::{lunar, CommandKind, Compiled, Heal, Resource, Rotation, Segment, Window};
use crate::timeline::{
    Action, ActionKind, Application, Element, Encounter, EndHit, Engine, Icd, ManualAxis, Position,
    Time,
};
use serde_json::json;
use std::collections::BTreeMap;

pub(super) fn compile(rotation: &Rotation) -> Result<Compiled, String> {
    let roots = rotation.roots()?;
    let upper = roots
        .iter()
        .map(|r| r.at.time + r.offset)
        .max()
        .unwrap_or_default();
    let (actors, special, resources) = rotation.rules();
    let mut encounter = Encounter {
        actors,
        special,
        end: upper,
        end_hit: rotation.axis.end_hit,
        initial_active: rotation.axis.slot(&rotation.axis.initial_active_slot)?,
        freezable: rotation.freezable.clone(),
        blizzard_strayer: rotation.blizzard_strayer,
    };
    // Some casts depend on the resources available when pressed. Calculate
    // their actual end first and re-run a shortened tail with a fresh clock.
    loop {
        let last = roots.iter().map(|r| r.at.root + 50).max().unwrap_or(0);
        let engine = encounter.start(&[], resources, last)?;
        let mut plan = Plan::new(rotation, &roots, &encounter)?;
        let trace = plan.execute(engine)?;
        let end = plan.completions.iter().copied().max().unwrap_or_default();
        if end != encounter.end {
            if end > encounter.end {
                return Err("rotation.end: computed duration exceeds the command horizon".into());
            }
            encounter.end = end;
            continue;
        }
        let manual = ManualAxis {
            encounter: encounter.clone(),
            actions: plan.actions,
            selections: rotation.selections.clone(),
            chevreuse: None,
            resources: Some(resources),
        };
        return Ok(Compiled {
            initial_active: encounter.initial_active,
            replay: manual.apply_selections(trace)?,
            segments: plan.segments,
            resources: plan.resources,
            windows: plan.windows,
            heals: plan.heals,
            end,
        });
    }
}

pub(super) fn app(gauge: f64) -> Application {
    Application { gauge, icd: None }
}
pub(super) fn grouped(group: &str, hits: u32, ms: u64) -> Application {
    Application {
        gauge: 1.0,
        icd: Some(Icd {
            group: group.into(),
            hits,
            interval: Time::ms(ms),
        }),
    }
}

pub(super) struct Attack {
    pub data: Segment,
    pub application: Option<Application>,
    pub impulse: bool,
    pub targets: Vec<usize>,
    pub tag: lunar::Tag,
}

impl Attack {
    pub fn new(
        root: &Root<'_>,
        part: impl Into<String>,
        delay: Time,
        index: usize,
        category: &str,
        element: Element,
    ) -> Self {
        let at = Position {
            time: root.at.time + delay,
            root: root.at.root + 20,
            ..root.at
        };
        Self {
            data: Segment {
                action: root.id().into(),
                part: part.into(),
                role: root.role,
                index,
                config: json!({}),
                element,
                category: category.into(),
                model: None,
                snapshot: None,
                at,
                params: json!({}),
                state: json!({}),
                talent_share: 1.0,
                quills: Vec::new(),
                catalog_ratio: Vec::new(),
            },
            application: None,
            impulse: true,
            targets: Vec::new(),
            tag: lunar::Tag::Ordinary,
        }
    }

    pub fn attachment(mut self, app: Application) -> Self {
        self.application = Some(app);
        self
    }
    pub fn tag(mut self, tag: lunar::Tag) -> Self {
        self.tag = tag;
        self
    }
    pub fn model(mut self, model: &str) -> Self {
        self.data.model = Some(model.into());
        self
    }
    pub fn at(mut self, at: Position) -> Self {
        self.data.at = at;
        self
    }

    pub fn action(&self, enabled: bool) -> Action {
        let s = &self.data;
        Action {
            id: s.action.clone(),
            part: s.part.clone(),
            at: s.at,
            role: s.role,
            targets: self.targets.clone(),
            enabled,
            kind: ActionKind::Hit {
                element: s.element,
                application: self.application.clone(),
                impulse: self.impulse,
            },
        }
    }
}

pub(super) enum Task {
    Switch(usize),
    Cast(usize),
    Hit(Box<Attack>),
    Timer(lunar::Timer),
    Heal(usize, &'static str, bool),
}

pub(super) struct Plan<'a> {
    pub rotation: &'a Rotation,
    pub roots: &'a [Root<'a>],
    pub encounter: &'a Encounter,
    queue: BTreeMap<(Position, String), Task>,
    pub completions: Vec<Time>,
    pub actions: Vec<Action>,
    pub segments: Vec<Segment>,
    pub resources: Vec<Resource>,
    pub windows: Vec<Window>,
    pub heals: Vec<Heal>,
}

impl<'a> Plan<'a> {
    fn new(
        rotation: &'a Rotation,
        roots: &'a [Root<'a>],
        encounter: &'a Encounter,
    ) -> Result<Self, String> {
        let mut plan = Self {
            rotation,
            roots,
            encounter,
            queue: BTreeMap::new(),
            completions: Vec::new(),
            actions: Vec::new(),
            segments: Vec::new(),
            resources: Vec::new(),
            windows: Vec::new(),
            heals: Vec::new(),
        };
        let mut previous = encounter.initial_active;
        for (i, root) in roots.iter().enumerate() {
            plan.completions.push(root.at.time + root.offset);
            let switch = root.command.kind == CommandKind::Switch;
            if switch || previous != root.role {
                let at = if switch {
                    root.at
                } else {
                    Position {
                        root: root.at.root - 1,
                        ..root.at
                    }
                };
                plan.schedule(at, format!("{}/switch", root.id()), Task::Switch(i));
                previous = root.role;
            }
            if !switch {
                plan.schedule(root.at, root.id().to_owned(), Task::Cast(i));
                match &*rotation.characters[root.role].name {
                    "Zibai" | "Illuga" | "Linnea" | "Columbina" => lunar::seed(&mut plan, i)?,
                    name => {
                        return Err(format!(
                            "rotation.{}: unsupported {name}/{}",
                            root.id(),
                            root.name()
                        ))
                    }
                }
            }
        }
        // Seeded persistent hits take their original chronological order.
        // Reactive children inherit the initiating command's order instead.
        let mut serial = 0;
        for ((mut at, key), mut task) in std::mem::take(&mut plan.queue) {
            if let Task::Hit(hit) = &mut task {
                at.order = serial;
                hit.data.at = at;
                serial += 1;
            }
            plan.queue.insert((at, key), task);
        }
        Ok(plan)
    }

    pub fn inside(&self, time: Time) -> bool {
        time < self.encounter.end
            || (time == self.encounter.end && self.encounter.end_hit == EndHit::Include)
    }

    pub fn schedule(&mut self, at: Position, id: String, task: Task) {
        if at.time <= self.encounter.end {
            self.queue.insert((at, id), task);
        }
    }

    pub fn hit(&mut self, mut attack: Attack) {
        if attack.targets.is_empty() {
            attack.targets = (0..self.encounter.freezable.len()).collect();
        }
        let s = &attack.data;
        if self.inside(s.at.time) {
            self.schedule(
                s.at,
                format!("{}/{}", s.action, s.part),
                Task::Hit(Box::new(attack)),
            );
        }
    }

    pub fn window(&mut self, role: usize, key: &str, start: Position, life: Time) -> usize {
        let index = self.windows.len();
        self.windows.push(Window {
            key: key.to_owned(),
            start,
            end: start.time + life,
            role,
            end_at: None,
        });
        index
    }

    pub fn covered(&self, key: &str, at: Position) -> bool {
        self.windows.iter().any(|w| w.key == key && w.covers(at))
    }

    fn execute(&mut self, mut engine: Engine<'_>) -> Result<crate::timeline::Replay, String> {
        let mut lunar = lunar::State::new(self);
        loop {
            let pending = self.queue.keys().next().map(|k| k.0);
            let first = engine.events.len();
            if let Some(at) = engine.next().filter(|&p| pending.is_none_or(|q| p <= q)) {
                engine.step(at)?;
            } else if let Some(((at, _), task)) = self.queue.pop_first() {
                engine.advance(at);
                lunar.prepare(self, &mut engine, at);
                match task {
                    Task::Switch(i) => {
                        let r = &self.roots[i];
                        let switch = Action {
                            id: r.id().into(),
                            part: "@switch".into(),
                            role: r.role,
                            at,
                            targets: Vec::new(),
                            enabled: true,
                            kind: ActionKind::Switch,
                        };
                        lunar.leave(self, engine.active, r.role, at);
                        engine.contact(&switch)?;
                    }
                    Task::Cast(i) => {
                        let root = &self.roots[i];
                        engine.command(root.id(), root.name(), root.role, at);
                        lunar.cast(self, &mut engine, i);
                    }
                    Task::Timer(timer) => lunar.timer(self, &mut engine, at, timer),
                    Task::Heal(i, healing, team) => {
                        let root = &self.roots[i];
                        if self.inside(at.time) {
                            self.heals.push(Heal {
                                at,
                                action: root.id().into(),
                                role: root.role,
                                healing: healing.into(),
                                recipients: if team {
                                    vec![0, 1, 2, 3]
                                } else {
                                    vec![engine.active]
                                },
                            });
                        }
                    }
                    Task::Hit(mut hit) => {
                        let enabled = lunar.before_hit(self, &mut engine, &mut hit);
                        let action = hit.action(enabled);
                        if enabled {
                            engine.contact(&action)?;
                            lunar.on_hit(self, &mut engine, &hit, first);
                            self.segments.push(hit.data);
                        }
                        self.actions.push(action);
                    }
                }
                engine.take_special()?;
            } else {
                break;
            }
            for event in &engine.events[first..] {
                lunar.on_event(self, event);
            }
        }
        engine.run()
    }
}
