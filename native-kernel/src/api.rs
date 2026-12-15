use crate::{
    equipment::Loadout,
    hit::Bound,
    input::{Input, Skill},
    panel::pieces,
    search::{SearchControl, SearchRequest},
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
    Transformative {
        input: Input,
    },
    Hit {
        input: Input,
        skill: Skill,
        branch: Option<String>,
        infusion: Option<crate::timeline::Element>,
    },
    Dsl {
        input: Input,
        source: String,
    },
    Search(Box<SearchRequest>),
    JointBatch(Box<crate::joint::batch::BatchRequest>),
    Joint(Box<crate::joint::JointRequest>),
    Gain {
        input: Input,
        source: Option<String>,
        goal: Option<Value>,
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
    Team {
        team: Box<crate::team::Team>,
    },
    TeamExpectation {
        team: Box<crate::team::Team>,
    },
}

pub fn execute_json(body: &str) -> Result<Value> {
    execute_json_with_control(
        body,
        &SearchControl {
            cancelled: &std::sync::atomic::AtomicBool::new(false),
            progress: &|_| {},
        },
    )
}

pub fn execute_json_with_control(body: &str, control: &SearchControl<'_>) -> Result<Value> {
    let request: Request =
        serde_json::from_str(body).map_err(|e| Failure::new("decode", "request", e.to_string()))?;
    let axis_error = |reason: String| Failure::new("timeline", "axis", reason);
    match &request {
        Request::Team { team } => Ok(json!(crate::team::evaluate(team, &[])?)),
        Request::TeamExpectation { team } => {
            match crate::joint::batch::reference(team, true, || {
                control.cancelled.load(std::sync::atomic::Ordering::Relaxed)
            })? {
                Some((summary, paths)) => {
                    Ok(json!({"summary":summary,"paths":paths,"cancelled":false}))
                }
                None => Ok(json!({"cancelled":true})),
            }
        }
        Request::Transformative { input } => crate::transformative::evaluate(input),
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
        Request::Search(request) => request.search(control),
        Request::JointBatch(request) => request.run(control),
        Request::Joint(request) => request.run(control),
        Request::Gain {
            input,
            source,
            goal,
            stat,
            step,
            count,
        } => crate::search::gain(input, source.as_deref(), goal.as_ref(), stat, *step, *count),
        Request::Dsl { input, source } => {
            let gear = pieces(&input.artifacts)?;
            crate::dsl::Plan::compile(input, source)?.preview(&gear.iter().collect::<Vec<_>>())
        }
        Request::Panel { input } | Request::Hit { input, .. } => {
            let gear = pieces(&input.artifacts)?;
            let panel =
                Loadout::prepare(input, true)?.equip(&gear.iter().collect::<Vec<_>>(), None)?;
            if let Request::Hit {
                skill,
                branch,
                infusion,
                ..
            } = &request
            {
                let branch = branch.as_deref().unwrap_or("normal");
                return Bound::bind_with_infusion(input, skill, branch, *infusion)?.describe(
                    &panel,
                    branch,
                    &input.character.name,
                );
            }
            Ok(panel.describe(&input.character.name))
        }
    }
}
