use super::TeamIds;
use crate::{panel::Piece, search::filters::InventoryItem, team::Team, Failure, Result};
use std::collections::HashMap;

/// One ID always points to the same inventory item for all four roles.
/// Reconstruct detail requests from those original values.
pub(crate) struct Catalog<'a> {
    pub entries: &'a [InventoryItem],
    pieces: Vec<Piece>,
    by_id: HashMap<u64, usize>,
}

impl<'a> Catalog<'a> {
    pub fn new(entries: &'a [InventoryItem]) -> Result<Self> {
        let mut pieces = Vec::with_capacity(entries.len());
        let mut by_id = HashMap::with_capacity(entries.len());
        for (i, entry) in entries.iter().enumerate() {
            let item = &entry.artifact;
            if by_id.insert(item.id, i).is_some() {
                return Err(Failure::new(
                    "input",
                    format!("inventory[{i}].id"),
                    format!("duplicate id {}", item.id),
                ));
            }
            pieces.push(Piece::new(item).map_err(|e| e.at(format!("inventory[{i}]")))?);
        }
        Ok(Self {
            entries,
            pieces,
            by_id,
        })
    }

    pub fn piece(&self, id: u64) -> Result<&Piece> {
        self.by_id
            .get(&id)
            .map(|&i| &self.pieces[i])
            .ok_or_else(|| Failure::new("input", "inventory", format!("missing artifact {id}")))
    }

    pub fn contains(&self, id: u64) -> bool {
        self.by_id.contains_key(&id)
    }

    pub fn select(&self, ids: &TeamIds) -> Result<[Vec<Piece>; 4]> {
        let mut gear = std::array::from_fn(|_| Vec::with_capacity(5));
        for (r, build) in ids.iter().enumerate() {
            for (slot, &id) in build.iter().enumerate() {
                let item = self.piece(id)?;
                if item.slot as usize != slot {
                    return Err(Failure::new(
                        "input",
                        format!("ids[{r}][{slot}]"),
                        format!("artifact {id} belongs to {:?}", item.slot),
                    ));
                }
                if ids[..r].iter().any(|other| other[slot] == id) {
                    return Err(Failure::new(
                        "input",
                        format!("ids[{r}][{slot}]"),
                        format!("artifact {id} already assigned"),
                    ));
                }
                gear[r].push(item.clone());
            }
        }
        Ok(gear)
    }

    pub fn team(&self, base: &Team, ids: &TeamIds) -> Team {
        let mut team = base.clone();
        for (input, row) in team.profiles.iter_mut().zip(ids) {
            input.artifacts = row
                .iter()
                .map(|id| self.entries[self.by_id[id]].artifact.clone())
                .collect();
        }
        team
    }
}
