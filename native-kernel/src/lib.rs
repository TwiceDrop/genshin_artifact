//! Native calculation engine. No runtime dependency on the web application.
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
mod panel;
mod search;
mod talents;

pub use api::execute_json;
pub use error::{Failure, Result};
pub mod reaction;
pub mod rotation;
pub mod special;
pub mod timeline;
