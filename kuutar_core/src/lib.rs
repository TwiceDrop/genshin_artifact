//! Native calculation engine. No runtime dependency on the web application.
mod analysis;
mod api;
mod branches;
mod buffs;
pub mod catalog;
mod characters;
mod dsl;
mod effects;
mod equipment;
mod error;
mod hit;
mod input;
mod interval;
pub mod jobs;
mod joint;
#[cfg(feature = "numeric")]
pub mod numeric;
mod panel;
mod potential;
mod roster;
mod scoring;
mod search;
mod skills;
mod support;
mod targets;
mod transformative;

pub use api::{execute_json, execute_json_with_control};
pub use error::{Failure, Result};
pub use search::{SearchControl, SearchProgress};
pub mod reaction;
pub mod rotation;
pub mod special;
pub mod team;
pub mod timeline;
