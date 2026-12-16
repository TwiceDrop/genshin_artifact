use crate::special::{Contribution, Contributor, Impact, Modifiers};
use crate::timeline::Position;
use serde::{Deserialize, Serialize};

/// Each participating role supplies its panel at the actual snapshot and
/// resistance at impact. A catalogue can also need its owner's DEF.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecialMember {
    pub role: usize,
    pub actor_id: String,
    pub level: u8,
    pub defense: f64,
    pub modifiers: Modifiers,
    pub resistance: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecialInput {
    pub event_id: String,
    pub target: usize,
    pub snapshot: Position,
    pub members: Vec<SpecialMember>,
}

/// One derived hit per target, even when several roles contributed damage.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpecialScore {
    pub event_id: String,
    pub target: usize,
    pub contributions: Vec<Contribution>,
}

impl SpecialInput {
    pub(super) fn resolve(&self, impact: &Impact, at: Position) -> Result<SpecialScore, String> {
        let error = |message: &str| {
            format!(
                "timeline.score[{}:{}]: {message}",
                self.event_id, self.target
            )
        };
        if self.snapshot != impact.snapshot {
            return Err(error("special hit snapshot does not match this replay"));
        }
        let mut members = [None; 4];
        for member in &self.members {
            let role = member.role;
            if !impact.contributors.contains(&role)
                && impact.catalog.as_ref().is_none_or(|c| c.owner != role)
            {
                return Err(error(&format!("unexpected special member {role}")));
            }
            if members[role].replace(member).is_some() {
                return Err(error(&format!("duplicate special member {role}")));
            }
            if !(1..=100).contains(&member.level) {
                return Err(error(&format!("member {role} level outside 1..=100")));
            }
        }
        for role in impact
            .contributors
            .iter()
            .copied()
            .chain(impact.catalog.as_ref().map(|c| c.owner))
        {
            if members[role].is_none() {
                return Err(error(&format!("missing special member {role}")));
            }
        }
        let contributions = impact.contributions(
            &[self.target],
            at,
            |role, _, _| {
                let member = members[role].unwrap();
                Contributor {
                    actor_id: &member.actor_id,
                    level: member.level,
                    defense: member.defense,
                    modifiers: member.modifiers,
                }
            },
            |role, _, _, _| members[role].unwrap().resistance,
        );
        Ok(SpecialScore {
            event_id: self.event_id.clone(),
            target: self.target,
            contributions,
        })
    }
}
