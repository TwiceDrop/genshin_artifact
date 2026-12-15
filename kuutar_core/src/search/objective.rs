use super::filters::{Direction, PanelGoal};
use crate::{
    dsl::{Plan, Scratch},
    equipment::Loadout,
    input::Input,
    panel::{Panel, Piece, Stat},
    Failure, Result,
};
use serde_json::Value;

pub(crate) enum Objective {
    Dsl(Box<Plan>),
    Panel(Box<Loadout>, PanelGoal),
    Common(Box<Loadout>, crate::targets::Common),
}

impl Objective {
    pub(super) fn allows_partial_gear(&self) -> bool {
        match self {
            Self::Dsl(plan) => !plan.segmented,
            Self::Common(..) => true,
            Self::Panel(..) => false,
        }
    }

    pub fn compile(input: &Input, source: Option<&str>, goal: Option<&Value>) -> Result<Self> {
        let named;
        let source = match (source, goal) {
            (Some(s), None) => s,
            (None, Some(g)) if g["kind"] == "panel" => {
                let panel_goal = serde_json::from_value(g.clone())
                    .map_err(|error| Failure::new("decode", "goal", error.to_string()))?;
                return Ok(Self::Panel(
                    Box::new(Loadout::prepare(input, false)?),
                    panel_goal,
                ));
            }
            (None, Some(g)) => {
                if let Some(common) = crate::targets::Common::bind(input, g)? {
                    return Ok(Self::Common(
                        Box::new(Loadout::prepare(input, false)?),
                        common,
                    ));
                }
                named = crate::targets::source(input, g)?;
                &named
            }
            _ => {
                return Err(Failure::new(
                    "input",
                    "goal",
                    "specify exactly one of source or goal",
                ))
            }
        };
        let plan = Plan::compile(input, source)?;
        plan.require_target()?;
        Ok(Self::Dsl(Box::new(plan)))
    }

    pub fn panel_goal(&self) -> Option<&PanelGoal> {
        match self {
            Self::Panel(_, g) => Some(g),
            Self::Dsl(_) | Self::Common(..) => None,
        }
    }

    pub fn ascending(&self) -> bool {
        self.panel_goal()
            .is_some_and(|g| matches!(g.direction, Direction::Asc))
    }

    pub fn base(&self) -> &Loadout {
        match self {
            Self::Dsl(plan) => plan.base(),
            Self::Panel(base, _) | Self::Common(base, _) => base,
        }
    }

    pub fn batch(
        &self,
        gear: &[&Piece],
        panel: Panel,
        verify: bool,
        scratch: &mut Scratch,
    ) -> Result<f64> {
        match self {
            Self::Dsl(plan) => plan.score_prepared(gear, panel, verify, scratch),
            Self::Panel(_, g) => Ok(g.metric.read(&panel)),
            Self::Common(_, g) => g.score(&panel),
        }
    }

    /// The retained build and every point of the gain curve use the normal
    /// calculator, without any cached panels or upper-bound estimates.
    pub fn exact(
        &self,
        gear: &[&Piece],
        bonus: Option<(Stat, f64)>,
        scratch: &mut Scratch,
    ) -> Result<f64> {
        match self {
            Self::Dsl(plan) => plan.score(gear, bonus, true, scratch),
            Self::Panel(base, g) => Ok(g.metric.read(&base.equip(gear, bonus)?)),
            Self::Common(base, g) => g.score(&base.equip(gear, bonus)?),
        }
    }
}
