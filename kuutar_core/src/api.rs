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
    AscensionHp,
    Support(Box<crate::support::SupportRequest>),
    Roster {
        query: crate::roster::Query,
    },
    Panel {
        input: Input,
    },
    Attributes {
        input: Input,
    },
    BuildPreviews(Box<crate::analysis::BuildPreviews>),
    Analysis {
        input: Input,
        skill: Skill,
        infusion: Option<crate::timeline::Element>,
    },
    CharacterPreview {
        input: Input,
        skills: Vec<Skill>,
        infusion: Option<crate::timeline::Element>,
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
    TargetSource {
        input: Input,
        goal: Value,
    },
    ValidateDsl {
        source: String,
    },
    Score {
        input: Input,
        source: Option<String>,
        goal: Option<Value>,
    },
    Search(Box<SearchRequest>),
    Curve(Box<crate::scoring::Curve>),
    DynamicScore(Box<crate::scoring::Dynamic>),
    BonusPerStat {
        input: Input,
        goal: Value,
    },
    JointBatch(Box<crate::joint::batch::BatchRequest>),
    Joint(Box<crate::joint::JointRequest>),
    Potential {
        inventory: Vec<crate::input::Artifact>,
        pf: crate::potential::Function,
    },
    ArtifactMarks {
        query: crate::potential::marks::Query,
    },
    ArtifactRank {
        input: Input,
        goal: Value,
        inventory: Vec<crate::input::Artifact>,
    },
    TheoreticalSet {
        input: Input,
        goal: Option<Value>,
        source: Option<String>,
        seed: Option<u64>,
    },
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
    TeamResult {
        team: Box<crate::team::Team>,
    },
    TeamPreview {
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
        Request::AscensionHp => Ok(crate::catalog::ascension_hp()),
        Request::Support(request) => request.run(),
        Request::Roster { query } => crate::roster::evaluate(query),
        Request::Attributes { input } => crate::analysis::attributes(input),
        Request::BuildPreviews(request) => request.run(control),
        Request::Analysis {
            input,
            skill,
            infusion,
        } => crate::analysis::single(input, skill, *infusion),
        Request::CharacterPreview {
            input,
            skills,
            infusion,
        } => crate::analysis::preview(input, skills, *infusion),
        Request::Team { team } => Ok(json!(crate::team::evaluate(team, &[])?)),
        Request::TeamResult { team } => crate::joint::batch::integrated_trace(team, control),
        Request::TeamPreview { team } => crate::team::preview(team),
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
        Request::Curve(request) => request.run(control),
        Request::DynamicScore(request) => request.run(control),
        Request::BonusPerStat { input, goal } => crate::scoring::bonus_per_stat(input, goal),
        Request::Score {
            input,
            source,
            goal,
        } => crate::search::score(input, source.as_deref(), goal.as_ref()),
        Request::JointBatch(request) => request.run(control),
        Request::Joint(request) => request.run(control),
        Request::Potential { inventory, pf } => crate::potential::evaluate(inventory, pf),
        Request::ArtifactMarks { query } => crate::potential::marks::evaluate(query),
        Request::ArtifactRank {
            input,
            goal,
            inventory,
        } => crate::potential::rank(input, goal, inventory),
        Request::TheoreticalSet {
            input,
            goal,
            source,
            seed,
        } => crate::potential::theoretical(input, source.as_deref(), goal.as_ref(), *seed, control),
        Request::Gain {
            input,
            source,
            goal,
            stat,
            step,
            count,
        } => crate::search::gain(input, source.as_deref(), goal.as_ref(), stat, *step, *count),
        Request::TargetSource { input, goal } => crate::targets::source(input, goal).map(Value::String),
        Request::ValidateDsl { source } => {
            crate::dsl::validate_syntax(source)?;
            Ok(json!(true))
        }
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
