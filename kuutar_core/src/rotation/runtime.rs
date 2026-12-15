use super::axis::Root;
use super::freeze;
use super::glimmer;
use super::stellar;
use super::wind;
use super::{lunar, CommandKind, Compiled, Heal, Resource, Rotation, Segment, Window};
use crate::timeline::{
    Action, ActionKind, Application, Element, Encounter, EndHit, Engine, Icd, ManualAxis, Position,
    Time,
};
use serde_json::json;
use std::collections::BTreeMap;

pub(super) fn compile(rotation: &Rotation, refunds: &[bool]) -> Result<Compiled, String> {
    let roots = rotation.roots()?;
    let upper = roots
        .iter()
        .map(|r| r.at.time + r.offset)
        .max()
        .unwrap_or_default();
    let allowance: u64 = rotation
        .characters
        .iter()
        .map(|c| match &*c.name {
            "Qiqi" => 1,
            "Sandrone" if c.constellation >= 6 => 12,
            "Odette" if c.constellation >= 4 => 5,
            "Diona" => 12,
            "Faruzan" => 33,
            "Sucrose" => 5,
            "Vesna" if c.constellation >= 6 => 9,
            "Anastasya" => 102,
            _ => 0,
        })
        .sum();
    let (actors, special, resources) = rotation.rules();
    let mut encounter = Encounter {
        actors,
        special,
        end: upper + Time::frames(allowance),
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
        let mut plan = Plan::new(rotation, &roots, &encounter, refunds)?;
        let trace = plan.execute(engine)?;
        let end = plan
            .completions
            .iter()
            .copied()
            .max()
            .unwrap_or_default()
            .max(plan.followup_end);
        if end != encounter.end {
            if end > encounter.end {
                return Err("rotation.end: computed duration exceeds the command horizon".into());
            }
            encounter.end = end;
            continue;
        }
        resolve_hidden(rotation, &mut plan.actions)?;
        let manual = ManualAxis {
            encounter: encounter.clone(),
            actions: plan.actions,
            selections: rotation.selections.clone(),
            chevreuse: None,
            resources: Some(resources),
        };
        let mut compiled = Compiled {
            initial_active: encounter.initial_active,
            // A direct stellar hit uses its dedicated formula. Its selected
            // ordinary reaction is still observable by event subscribers.
            replay: manual.apply_selections(trace, |hit| {
                plan.segments
                    .iter()
                    .any(|s| s.action == hit.action && s.part == hit.part && s.model.is_none())
            })?,
            segments: plan.segments,
            resources: plan.resources,
            windows: plan.windows,
            heals: plan.heals,
            hp_drains: plan.hp_drains,
            energy: plan.energy,
            rolls: plan.rolls,
            special_changes: plan.special_changes,
            tearsong: Default::default(),
            end,
        };
        freeze::tearsong::resolve(rotation, &mut compiled);
        for s in &mut compiled.segments {
            s.options = crate::timeline::options(s.element);
        }
        return Ok(compiled);
    }
}

/// An alternate constellation timing or an excluded last frame can hide a
/// previously selected segment. Prove that the segment and its element exist
/// with the same command declarations before keeping a dormant choice.
fn resolve_hidden(rotation: &Rotation, actions: &mut Vec<Action>) -> Result<(), String> {
    let missing: Vec<_> = rotation
        .selections
        .iter()
        .filter(|selected| {
            !actions
                .iter()
                .any(|a| a.id == selected.action && a.part == selected.part)
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let mut observed = rotation.clone();
    observed.selections.clear();
    observed.axis.end_hit = EndHit::Include;
    for action in &mut observed.axis.timeline {
        if missing.iter().any(|s| s.action == action.id) {
            action.when = None;
        }
    }
    let mut paths = vec![observed.compile()?];
    if !paths[0].rolls.is_empty() {
        // Each charged channel can trigger at most one roll per pulse.
        let mut accepted = Vec::new();
        loop {
            accepted.resize(paths.last().unwrap().rolls.len(), true);
            let branch = observed.compile_with_refunds(&accepted)?;
            let complete = branch.rolls.len() <= accepted.len();
            paths.push(branch);
            if complete {
                break;
            }
        }
    }
    for selected in missing {
        if let Some(s) = paths
            .iter()
            .flat_map(|path| &path.segments)
            .find(|s| s.action == selected.action && s.part == selected.part)
        {
            actions.push(Action {
                id: s.action.clone(),
                part: s.part.clone(),
                at: s.at,
                role: s.role,
                targets: s.targets.clone(),
                enabled: false,
                kind: ActionKind::Hit {
                    element: s.element,
                    application: None,
                    impulse: false,
                },
            });
        }
    }
    Ok(())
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
                targets: Vec::new(),
                action: root.id().into(),
                part: part.into(),
                role: root.role,
                index,
                config: json!({}),
                element,
                options: Vec::new(),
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
    Freeze(freeze::Timer),
    Stellar(stellar::Timer),
    Wind(wind::Timer),
    Glimmer(glimmer::Timer),
    Heal(usize, &'static str, bool),
}

pub(super) struct Plan<'a> {
    pub rotation: &'a Rotation,
    pub roots: &'a [Root<'a>],
    pub encounter: &'a Encounter,
    queue: BTreeMap<(Position, String), Task>,
    hit_order: i32,
    pub completions: Vec<Time>,
    pub actions: Vec<Action>,
    pub segments: Vec<Segment>,
    pub resources: Vec<Resource>,
    pub windows: Vec<Window>,
    pub heals: Vec<Heal>,
    pub hp_drains: Vec<super::HpDrain>,
    pub energy: Vec<super::EnergyGrant>,
    pub refunds: &'a [bool],
    pub rolls: Vec<super::Roll>,
    special_changes: Vec<(Position, crate::special::SpecialState)>,
    pub followup_end: Time,
}

impl<'a> Plan<'a> {
    fn new(
        rotation: &'a Rotation,
        roots: &'a [Root<'a>],
        encounter: &'a Encounter,
        refunds: &'a [bool],
    ) -> Result<Self, String> {
        let mut plan = Self {
            rotation,
            roots,
            encounter,
            queue: BTreeMap::new(),
            hit_order: 0,
            completions: Vec::new(),
            actions: Vec::new(),
            segments: Vec::new(),
            resources: Vec::new(),
            windows: Vec::new(),
            heals: Vec::new(),
            hp_drains: Vec::new(),
            energy: Vec::new(),
            refunds,
            rolls: Vec::new(),
            special_changes: Vec::new(),
            followup_end: Time::default(),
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
                    "Vesna" | "Faruzan" | "Sucrose" => wind::seed(&mut plan, i),
                    "AetherCryo" | "LumineCryo" | "Anastasya" | "Danica" | "Diona" => {
                        glimmer::seed(&mut plan, i)
                    }
                    "Zibai" | "Illuga" | "Linnea" | "Columbina" => lunar::seed(&mut plan, i)?,
                    "Skirk" | "Mona" | "Furina" | "Escoffier" | "Vodyanitsa" => {
                        freeze::seed(&mut plan, i)
                    }
                    "Sandrone" | "Alyosha" | "YaeMiko" | "Qiqi" | "Odette" | "Mitya"
                    | "Valeriy" => stellar::seed(&mut plan, i),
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
        plan.hit_order = serial;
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

    /// Dynamic contacts without an inherited order take their position when
    /// their timer fires. This also orders two casts of the same owner at a
    /// common timestamp with a delayed reaction from an earlier stage.
    pub fn assign_order(&mut self, h: &mut Attack) {
        h.data.at.order = self.hit_order;
        self.hit_order += 1;
    }

    pub fn emit(&mut self, mut h: Attack) {
        self.assign_order(&mut h);
        self.hit(h);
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

    pub fn role(&self, name: &str) -> Option<usize> {
        self.rotation.characters.iter().position(|c| c.name == name)
    }

    pub fn child(
        &self,
        s: &Segment,
        key: &str,
        delay: Time,
        role: usize,
        index: usize,
        category: &str,
        element: Element,
    ) -> Attack {
        let root = self.roots.iter().find(|r| r.id() == s.action).unwrap();
        let at = Position {
            time: s.at.time + delay,
            step: if delay == Time::default() {
                s.at.step + 1
            } else {
                0
            },
            ..s.at
        };
        let mut h = Attack::new(
            root,
            format!("{}/{key}", s.part),
            Time::default(),
            index,
            category,
            element,
        )
        .at(at);
        h.data.role = role;
        h
    }

    pub fn follow(&mut self, s: &Segment, hit: Attack) {
        let root = self.roots.iter().find(|r| r.id() == s.action).unwrap();
        if root.at.time <= s.at.time && s.at.time <= root.at.time + root.offset {
            self.followup_end = self.followup_end.max(hit.data.at.time);
        }
        self.hit(hit);
    }

    pub fn heal(&mut self, i: usize, t: Time, kind: &'static str, team: bool) {
        let r = &self.roots[i];
        let at = Position {
            time: t,
            root: r.at.root + 10,
            ..r.at
        };
        self.schedule(
            at,
            format!("{}/heal/{kind}", r.id()),
            Task::Heal(i, kind, team),
        );
    }

    pub fn recast(&self, i: usize, skill: &str) -> Option<Position> {
        self.roots[i + 1..]
            .iter()
            .find(|a| a.role == self.roots[i].role && a.is_cast(skill))
            .map(|a| a.at)
    }

    fn execute(&mut self, mut engine: Engine<'_>) -> Result<crate::timeline::Replay, String> {
        let mut lunar = lunar::State::new(self);
        let mut freeze = freeze::State::default();
        let mut stellar = stellar::State::default();
        let mut wind = wind::State::default();
        let mut glimmer = glimmer::State::default();
        loop {
            let pending = self.queue.keys().next().map(|k| k.0);
            let first = engine.events.len();
            let resolved;
            if let Some(at) = engine.next().filter(|&p| pending.is_none_or(|q| p <= q)) {
                resolved = at;
                stellar.advance(self, at, engine.active);
                engine.step(at)?;
            } else if let Some(((at, _), task)) = self.queue.pop_first() {
                resolved = Position {
                    step: at.step + 1,
                    ..at
                };
                engine.advance(at);
                let state = engine.special.state();
                if self.special_changes.last().is_none_or(|(_, s)| *s != state) {
                    self.special_changes.push((at, state));
                }
                stellar.advance(self, at, engine.active);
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
                        freeze.leave(self, engine.active, r.role, at);
                        stellar.leave(self, engine.active, r.role, at);
                        wind.leave(self, engine.active, i, at);
                        glimmer.switch(self, &engine, i, at);
                        engine.contact(&switch)?;
                    }
                    Task::Cast(i) => {
                        let root = &self.roots[i];
                        let key = engine.command(root.id(), root.name(), root.role, at);
                        lunar.cast(self, &mut engine, i);
                        freeze.cast(self, &mut engine, i)?;
                        stellar.cast(self, &mut engine, i, &key);
                        wind.cast(self, i);
                        glimmer.cast(self, &engine, i);
                    }
                    Task::Timer(timer) => lunar.timer(self, &mut engine, at, timer),
                    Task::Freeze(timer) => freeze.timer(self, &engine, at, timer),
                    Task::Stellar(timer) => stellar.timer(self, &mut engine, at, timer),
                    Task::Wind(timer) => wind.timer(self, &engine, at, timer),
                    Task::Glimmer(timer) => glimmer.timer(self, &engine, at, timer),
                    Task::Heal(i, healing, team) => {
                        let root = &self.roots[i];
                        if self.inside(at.time) {
                            if healing == "vodyanitsa.skill"
                                && self.rotation.characters[root.role].constellation >= 1
                            {
                                self.window(
                                    root.role,
                                    "vodyanitsa.c1",
                                    Position {
                                        step: at.step + 1,
                                        ..at
                                    },
                                    Time::ms(5000),
                                );
                            }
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
                        let enabled = freeze.before(self, &engine, &mut hit)
                            && lunar.before_hit(self, &mut engine, &mut hit);
                        if enabled {
                            glimmer.before(self, &engine, &mut hit);
                            wind.before(self, &engine, &mut hit);
                            stellar.before(self, &engine, &mut hit);
                        }
                        let action = hit.action(enabled);
                        if enabled {
                            engine.contact(&action)?;
                            lunar.on_hit(self, &mut engine, &hit, first);
                            freeze.after(self, &engine, &hit);
                            hit.data.targets = hit.targets.clone();
                            stellar.after(self, &engine, &hit, first);
                            wind.after(self, &engine, &hit);
                            glimmer.after(self, &engine, &hit, first);
                            self.segments.push(hit.data);
                        }
                        self.actions.push(action);
                    }
                }
                engine.take_special()?;
            } else {
                break;
            }
            let state = engine.special.state();
            if self.special_changes.last().is_none_or(|(_, s)| *s != state) {
                self.special_changes.push((resolved, state));
            }
            for event in &engine.events[first..] {
                lunar.on_event(self, event);
                freeze.event(self, &engine, event);
                stellar.event(self, &engine, event);
                wind.event(self, &engine, event);
            }
        }
        self.hp_drains.sort_by_key(|d| d.at);
        self.heals.sort_by_key(|h| h.at);
        self.energy.sort_by_key(|e| e.at);
        self.special_changes.sort_by_key(|(at, _)| *at);
        engine.run()
    }
}
