use super::{
    BubbleTiming, BubbleTrigger, Element, ManualEffect, ManualReaction, Omen, Outcome, Position,
    Priority, Target,
};
use crate::special::{SpecialKind, SpecialState};
use serde::Serialize;

/// Position, source and active role are kept even for background attacks.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Event {
    pub id: String,
    pub parent: Option<String>,
    pub action: String,
    pub part: String,
    pub at: Position,
    pub role: usize,
    pub active: usize,
    pub targets: Vec<usize>,
    pub kind: EventKind,
    pub special_before: Option<SpecialState>,
    /// State immediately before a hit, independently for each affected foe.
    pub before: Vec<HitStatus>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum EventKind {
    Switch,
    Command {
        name: String,
    },
    MonaBurst {
        talent: u8,
        timing: BubbleTiming,
    },
    BubblePopped {
        reason: BubbleTrigger,
    },
    MonaBubble,
    Hit {
        element: Element,
        impulse: bool,
    },
    Apply {
        element: Element,
    },
    Application {
        element: Element,
        gauge: f64,
        accepted: bool,
        result: Outcome,
        after: Target,
    },
    Frozen,
    Thaw(ThawReason),
    Special(SpecialKind),
    Manual {
        reaction: ManualReaction,
        effect: ManualEffect,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ThawReason {
    Natural,
    Reaction,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct HitStatus {
    pub target: usize,
    pub aura: Target,
    pub resonance_crit: f64,
    pub blizzard_crit: f64,
    pub omen_bonus: f64,
    /// Active reductions, as fractions, before this hit applies an element.
    pub physical_res_minus: f64,
    pub pyro_electro_res_minus: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Replay {
    pub events: Vec<Event>,
    pub targets: Vec<Target>,
    pub special: SpecialState,
    pub omen: Vec<Omen>,
    pub priority: Vec<Priority>,
}

impl Event {
    pub(super) fn chronological(&self, other: &Self) -> std::cmp::Ordering {
        self.at.cmp(&other.at).then_with(|| self.id.cmp(&other.id))
    }
    pub fn is_character_hit(&self) -> bool {
        matches!(self.kind, EventKind::Hit { .. } | EventKind::MonaBubble)
    }

    pub fn hit_element(&self) -> Option<Element> {
        match &self.kind {
            EventKind::Hit { element, .. } => Some(*element),
            EventKind::MonaBubble => Some(Element::Hydro),
            EventKind::Special(SpecialKind::Hit(hit)) => Some(hit.element()),
            _ => None,
        }
    }

    pub(super) fn child(&self, label: &str, at: Position, target: usize, kind: EventKind) -> Self {
        Self {
            id: format!("{}/{label}/{target}", self.id),
            parent: Some(self.id.clone()),
            action: self.action.clone(),
            part: self.part.clone(),
            at,
            role: self.role,
            active: self.active,
            targets: vec![target],
            kind,
            special_before: None,
            before: Vec::new(),
        }
    }
}
