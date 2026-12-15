//! Combat clock, applications and freeze.

use serde::{Deserialize, Serialize};

mod aura;
mod clock;
mod event;
mod input;
mod manual;
mod mona;
mod runtime;
pub(crate) use runtime::Engine;

pub use aura::{Aura, Contact, Frozen, Outcome, Target};
pub use clock::{Position, Time};
pub use event::{Event, EventKind, HitStatus, Replay, ThawReason};
pub use input::{Action, ActionKind, Application, Encounter, EndHit, Icd};
pub use manual::{
    amplification, options, Candidate, Gate, HitInput, HitScore, ManualAxis, ManualEffect,
    ManualReaction, Priority, Score, Selection, SpecialInput, SpecialMember, SpecialScore,
};
pub use mona::{BubbleTiming, BubbleTrigger, Omen};

/// Actual element of a contact, after infusion or conversion.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Element {
    Hydro,
    Cryo,
    Electro,
    Geo,
    Anemo,
    Pyro,
    Dendro,
    Physical,
}
