use super::{BeaconGrant, CatalogProjection};
use crate::timeline::{Contact, Element, Position, Time};
use serde::Serialize;

/// The event owns the contact. A ranked contribution never creates an
/// extra application, bubble impulse or hit trigger.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpecialEvent {
    pub id: String,
    pub parent: String,
    pub at: Position,
    pub role: usize,
    pub targets: Vec<usize>,
    pub kind: SpecialKind,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum SpecialKind {
    StellarConduct,
    BeaconGained {
        source: BeaconGrant,
        before: u8,
        after: u8,
        crit_stacks: u8,
        overflow: u8,
    },
    FieldCreated {
        until: Time,
    },
    FieldRefreshed {
        until: Time,
    },
    FieldRecorded {
        count: u8,
    },
    FieldSettled {
        count: u8,
        coefficient: f64,
    },
    FieldExpired,
    LunarCrystallize {
        count: u8,
        contributors: Vec<usize>,
        consumed: f64,
    },
    Harmony {
        contributors: Vec<usize>,
    },
    Launch {
        frame: u8,
        contributors: Vec<usize>,
        domain_double: bool,
    },
    CatalogChanged {
        previous: f64,
        remaining: f64,
    },
    StellarSwirl {
        contributors: Vec<usize>,
        stacks: u8,
    },
    VortexBurst {
        stacks: u8,
    },
    Hit(Impact),
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
pub enum ImpactKind {
    Harmony,
    Wind,
    Vortex,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Impact {
    pub kind: ImpactKind,
    pub snapshot: Position,
    pub contributors: Vec<usize>,
    /// Level-based coefficient, including any enhanced stellar coefficient.
    pub coefficient: f64,
    pub domain_double: bool,
    pub catalog: Option<CatalogProjection>,
}

impl Impact {
    pub fn element(&self) -> Element {
        match self.kind {
            ImpactKind::Harmony => Element::Geo,
            ImpactKind::Wind => Element::Anemo,
            ImpactKind::Vortex => Element::Cryo,
        }
    }
}

impl SpecialEvent {
    pub fn hit_element(&self) -> Option<Element> {
        let SpecialKind::Hit(hit) = &self.kind else {
            return None;
        };
        Some(hit.element())
    }

    pub fn application(&self) -> Option<(Element, f64)> {
        (self.hit_element() == Some(Element::Cryo)).then_some((Element::Cryo, 1.0))
    }

    pub(super) fn contact(e: &Contact, key: &str, step: u32, kind: SpecialKind) -> Self {
        Self {
            id: format!("{}/{key}/{}", e.id, e.target),
            parent: e.id.clone(),
            at: Position {
                step: e.at.step + step,
                ..e.at
            },
            role: e.role,
            targets: vec![e.target],
            kind,
        }
    }

    pub(super) fn after(&self) -> Position {
        Position {
            step: self.at.step + 1,
            ..self.at
        }
    }

    pub(super) fn child(&self, key: &str, at: Position, kind: SpecialKind) -> Self {
        Self {
            id: format!("{}/{key}", self.id),
            parent: self.id.clone(),
            at,
            role: self.role,
            targets: self.targets.clone(),
            kind,
        }
    }
}

pub(super) fn position(time: Time, root: i32) -> Position {
    Position {
        time,
        root,
        order: 0,
        step: 0,
    }
}
