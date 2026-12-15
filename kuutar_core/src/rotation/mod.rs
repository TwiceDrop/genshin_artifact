//! Compile player commands into resolved contacts and dispatch them on the
//! same clock as attachments, finite resources and delayed projectiles.
mod axis;
pub(crate) mod freeze;
mod glimmer;
pub(crate) mod lunar;
mod runtime;
pub(crate) mod stellar;
mod wind;

pub use crate::input::Character;
use crate::timeline::{Element, Event, EventKind, Position, Replay, Selection, Time};
pub use axis::{catalog, ActionRule, Axis, Command, CommandKind, Condition, Member, Package};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rotation {
    pub axis: Axis,
    pub characters: [Character; 4],
    pub freezable: Vec<bool>,
    pub blizzard_strayer: [bool; 4],
    pub selections: Vec<Selection>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Segment {
    pub targets: Vec<usize>,
    pub action: String,
    pub part: String,
    pub role: usize,
    pub index: usize,
    pub config: Value,
    pub element: Element,
    pub options: Vec<crate::timeline::ManualReaction>,
    pub category: String,
    pub model: Option<String>,
    pub snapshot: Option<Position>,
    pub at: Position,
    pub params: Value,
    pub state: Value,
    pub talent_share: f64,
    pub quills: Vec<bool>,
    pub catalog_ratio: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Resource {
    pub at: Position,
    pub role: usize,
    pub action: String,
    pub resource: String,
    pub before: f64,
    pub after: f64,
    pub reason: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Window {
    pub key: String,
    pub role: usize,
    pub start: Position,
    pub end: Time,
    pub end_at: Option<Position>,
}

impl Window {
    pub fn covers(&self, at: Position) -> bool {
        self.start <= at && self.end_at.map_or(at.time < self.end, |until| at < until)
    }

    fn close_after(&mut self, at: Position) {
        self.end = at.time;
        self.end_at = Some(Position {
            step: at.step + 1,
            ..at
        });
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Heal {
    pub at: Position,
    pub role: usize,
    pub action: String,
    pub healing: String,
    pub recipients: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HpDrain {
    pub at: Position,
    pub role: usize,
    pub action: String,
    pub part: String,
    pub ratio: f64,
    pub current_hp: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EnergyGrant {
    pub at: Position,
    pub role: usize,
    pub action: String,
    pub amount: f64,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Roll {
    pub key: String,
    pub probability: f64,
    pub taken: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Compiled {
    pub initial_active: usize,
    pub replay: Replay,
    pub segments: Vec<Segment>,
    pub resources: Vec<Resource>,
    pub windows: Vec<Window>,
    pub heals: Vec<Heal>,
    pub hp_drains: Vec<HpDrain>,
    pub energy: Vec<EnergyGrant>,
    pub rolls: Vec<Roll>,
    /// Changes on the shared clock, including timers between actual hits.
    #[serde(skip)]
    pub(crate) special_changes: Vec<(Position, crate::special::SpecialState)>,
    #[serde(skip)]
    pub(crate) tearsong: std::collections::HashMap<String, [usize; 4]>,
    pub end: Time,
}

impl Compiled {
    pub fn special_at(&self, at: Position) -> Option<crate::special::SpecialState> {
        let index = self.special_changes.partition_point(|(t, _)| *t <= at);
        index.checked_sub(1).map(|n| self.special_changes[n].1)
    }

    pub fn active_at(&self, at: Position) -> usize {
        self.replay
            .events
            .iter()
            .rev()
            .find(|event| event.at <= at && matches!(event.kind, EventKind::Switch))
            .map_or(self.initial_active, |event| event.active)
    }

    pub fn covered(&self, key: &str, at: Position) -> bool {
        self.windows.iter().any(|w| w.key == key && w.covers(at))
    }

    pub fn segment(&self, event: &Event) -> Option<&Segment> {
        if !event.is_character_hit() {
            return None;
        }
        self.segments.iter().find(|s| {
            s.action == event.action
                && s.part == event.part
                && s.at == event.at
                && s.targets == event.targets
        })
    }
}

impl Rotation {
    pub(crate) fn team_skill2(&self, role: usize, elements: &[Element; 4]) -> usize {
        let hydro_cryo = elements
            .iter()
            .all(|e| matches!(e, Element::Cryo | Element::Hydro));
        let bonus = hydro_cryo && self.characters.iter().any(|c| c.name == "Skirk");
        (self.characters[role].skill2 + usize::from(bonus)).min(14)
    }

    pub fn compile(&self) -> Result<Compiled, String> {
        self.compile_with_refunds(&[])
    }

    /// Each bit belongs to one live Mitya C6 pulse on this path. Unspecified
    /// suffixes use the deterministic, no-refund action-axis preview.
    pub fn compile_with_refunds(&self, refunds: &[bool]) -> Result<Compiled, String> {
        runtime::compile(self, refunds)
    }
}
