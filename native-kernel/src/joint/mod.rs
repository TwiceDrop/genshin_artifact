//! Four roles draw from one shared artifact inventory.
pub(crate) mod batch;
pub(crate) mod catalog;
mod probability;

/// Rows follow the rotation's role order. Columns are flower, feather,
/// sands, goblet and circlet, using the exact inventory identifiers.
pub(crate) type TeamIds=[[u64;5];4];
