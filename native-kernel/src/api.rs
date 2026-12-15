use crate::{
    equipment::Loadout,
    hit::Bound,
    input::{Artifact, Input, Skill},
    panel::pieces,
    timeline::{Candidate, ManualAxis},
    Failure, Result,
};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Panel {
        input: Input,
    },
    Hit {
        input: Input,
        skill: Skill,
        branch: Option<String>,
    },
    Dsl {
        input: Input,
        source: String,
    },
    Search {
        input: Input,
        source: String,
        inventory: Vec<Artifact>,
        limit: usize,
        verify: bool,
    },
    Gain {
        input: Input,
        source: String,
        stat: String,
        step: f64,
        count: usize,
    },
    Replay {
        axis: ManualAxis,
    },
    ReactionOptions {
        axis: ManualAxis,
        action: String,
        part: String,
    },
    ScoreBatch {
        axis: ManualAxis,
        candidates: Vec<Candidate>,
    },
    Rotation {
        rotation: Box<crate::rotation::Rotation>,
    },
}

pub fn execute_json(body: &str) -> Result<Value> {
    let request: Request =
        serde_json::from_str(body).map_err(|e| Failure::new("decode", "request", e.to_string()))?;
    let axis_error = |reason: String| Failure::new("timeline", "axis", reason);
    match &request {
        Request::Replay { axis } => Ok(json!(axis.replay().map_err(axis_error)?)),
        Request::ReactionOptions { axis, action, part } => {
            Ok(json!(axis.choices(action, part).map_err(axis_error)?))
        }
        Request::ScoreBatch { axis, candidates } => {
            Ok(json!(axis.score_batch(candidates).map_err(axis_error)?))
        }
        Request::Rotation { rotation } => Ok(json!(rotation
            .compile()
            .map_err(|reason| Failure::new("rotation", "axis", reason))?)),
        Request::Search {
            input,
            source,
            inventory,
            limit,
            verify,
        } => crate::search::search(input, source, inventory, *limit, *verify),
        Request::Gain {
            input,
            source,
            stat,
            step,
            count,
        } => crate::search::gain(input, source, stat, *step, *count),
        Request::Dsl { input, source } => {
            let gear = pieces(&input.artifacts)?;
            crate::dsl::Plan::compile(input, source)?.preview(&gear.iter().collect::<Vec<_>>())
        }
        Request::Panel { input } | Request::Hit { input, .. } => {
            let gear = pieces(&input.artifacts)?;
            let panel =
                Loadout::prepare(input, true)?.equip(&gear.iter().collect::<Vec<_>>(), None)?;
            if let Request::Hit { skill, branch, .. } = &request {
                let branch = branch.as_deref().unwrap_or("normal");
                return Bound::bind(input, skill, branch)?.describe(
                    &panel,
                    branch,
                    &input.character.name,
                );
            }
            Ok(panel.describe(&input.character.name))
        }
    }
}
