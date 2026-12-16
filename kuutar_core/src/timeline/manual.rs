use super::{Action, ActionKind, Element, Encounter, Time};
use crate::special::SpecialResources;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

mod contributors;
mod effects;
mod score;
pub use contributors::{SpecialInput, SpecialMember, SpecialScore};
pub use effects::{ManualEffect, Priority};
pub use score::{Candidate, Gate, HitInput, HitScore, Score};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum ManualReaction {
    Vaporize,
    Melt,
    Overload,
    Superconduct,
    ElectroCharged,
    Burning,
    Swirl(Element),
    Crystallize(Element),
}

/// No selection means no manual reaction. Frozen and special reactions are
/// never exposed as switches. The input is the resolved contact element.
pub fn options(element: Element) -> Vec<ManualReaction> {
    use Element::*;
    use ManualReaction::*;
    const COLORS: [Element; 4] = [Pyro, Hydro, Cryo, Electro];
    match element {
        Pyro => vec![Vaporize, Melt, Overload, Burning],
        Hydro => vec![Vaporize, ElectroCharged],
        Cryo => vec![Melt, Superconduct],
        Electro => vec![Overload, Superconduct, ElectroCharged],
        Anemo => COLORS.map(Swirl).into(),
        Geo => COLORS.map(Crystallize).into(),
        Dendro => vec![Burning],
        Physical => Vec::new(),
    }
}

/// The same mastery coefficient applies in the single-character calculator
/// and the rotation. Bonus is a fraction. A non-amplifying pair has no factor.
pub fn amplification(
    reaction: ManualReaction,
    element: Element,
    mastery: f64,
    bonus: f64,
) -> Option<f64> {
    use Element::*;
    use ManualReaction::*;
    let base = match (reaction, element) {
        (Vaporize, Pyro) | (Melt, Cryo) => 1.5,
        (Vaporize, Hydro) | (Melt, Pyro) => 2.0,
        _ => return None,
    };
    Some(base * (1.0 + 25.0 * mastery / (9.0 * (mastery + 1400.0)) + bonus))
}

/// A new axis has an explicit selection list, even when deliberately empty.
/// An old axis has no such field and must keep going to its original reader.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualAxis {
    pub encounter: Encounter,
    pub actions: Vec<Action>,
    pub selections: Vec<Selection>,
    /// Slot with the unlocked talent. Team eligibility is checked at replay.
    pub chevreuse: Option<usize>,
    pub resources: Option<SpecialResources>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub action: String,
    pub part: String,
    pub reactions: Vec<ManualReaction>,
}

impl ActionKind {
    pub fn options(&self) -> Vec<ManualReaction> {
        match self {
            Self::Hit { element, .. } => options(*element),
            // Only the eventual damage segment of the burst is selectable.
            Self::MonaBurst { .. } => options(Element::Hydro),
            Self::Switch | Self::Apply { .. } => Vec::new(),
        }
    }
}

impl ManualAxis {
    pub fn choices(&self, action: &str, part: &str) -> Result<Vec<ManualReaction>, String> {
        self.actions
            .iter()
            .find(|a| a.id == action && a.part == part)
            .map(|a| a.kind.options())
            .ok_or_else(|| format!("timeline.selections[{action}/{part}]: unknown action segment"))
    }

    fn check_selection(
        &self,
        action: &str,
        part: &str,
        reactions: &[ManualReaction],
    ) -> Result<(), String> {
        use ManualReaction::*;
        let available = self.choices(action, part)?;
        let mut seen = HashSet::new();
        for r in reactions {
            if !available.contains(r) || !seen.insert(r) {
                return Err(format!(
                    "timeline.selections[{action}/{part}]: invalid or duplicate {r:?}"
                ));
            }
        }
        if seen.contains(&Vaporize) && seen.contains(&Melt) {
            return Err(format!(
                "timeline.selections[{action}/{part}]: Vaporize and Melt are mutually exclusive"
            ));
        }
        Ok(())
    }

    pub fn select(
        &mut self,
        action: &str,
        part: &str,
        reactions: Vec<ManualReaction>,
    ) -> Result<(), String> {
        self.check_selection(action, part, &reactions)?;
        let found = self
            .selections
            .iter()
            .position(|s| s.action == action && s.part == part);
        if let Some(index) = found {
            if reactions.is_empty() {
                self.selections.remove(index);
            } else {
                self.selections[index].reactions = reactions;
            }
        } else if !reactions.is_empty() {
            self.selections.push(Selection {
                action: action.to_owned(),
                part: part.to_owned(),
                reactions,
            });
        }
        Ok(())
    }

    fn instance(&self, id: &str) -> Result<Vec<usize>, String> {
        let rows: Vec<_> = self
            .actions
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (a.id == id).then_some(i))
            .collect();
        if rows.is_empty() {
            return Err(format!("timeline.actions[{id}]: unknown instance"));
        }
        Ok(rows)
    }

    /// Move all segments as one cast. Keep their relative offsets and the
    /// grouping used for same-tick action order. Edits are atomic on failure.
    pub fn move_action(&mut self, id: &str, time: Time, root: i32) -> Result<(), String> {
        let rows = self.instance(id)?;
        let first = rows.iter().map(|&i| self.actions[i].at).min().unwrap();
        let positions = rows
            .iter()
            .map(|&i| {
                let mut at = self.actions[i].at;
                let error = || format!("timeline.actions[{id}]: position out of range");
                let absolute = time
                    .ticks()
                    .checked_add((at.time - first.time).ticks())
                    .ok_or_else(error)?;
                let order = i64::from(root) + i64::from(at.root) - i64::from(first.root);
                at.root = i32::try_from(order).map_err(|_| error())?;
                if at.root < 0 || at.root > i32::MAX - 20 {
                    return Err(error());
                }
                at.time = Time::from_ticks(absolute);
                Ok(at)
            })
            .collect::<Result<Vec<_>, String>>()?;
        for (index, at) in rows.into_iter().zip(positions) {
            self.actions[index].at = at;
        }
        Ok(())
    }

    pub fn copy_action(&mut self, id: &str, new_id: &str) -> Result<(), String> {
        if self.actions.iter().any(|a| a.id == new_id) {
            return Err(format!(
                "timeline.actions[{new_id}]: instance already exists"
            ));
        }
        let rows = self.instance(id)?;
        for i in rows {
            let mut copy = self.actions[i].clone();
            copy.id = new_id.to_owned();
            self.actions.push(copy);
        }
        for i in 0..self.selections.len() {
            if self.selections[i].action == id {
                let mut copy = self.selections[i].clone();
                copy.action = new_id.to_owned();
                self.selections.push(copy);
            }
        }
        Ok(())
    }

    pub fn remove_action(&mut self, id: &str) -> Result<(), String> {
        self.instance(id)?;
        self.actions.retain(|a| a.id != id);
        self.selections.retain(|s| s.action != id);
        Ok(())
    }
}
