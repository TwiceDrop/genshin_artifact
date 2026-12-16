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
        panel: &Panel,
        verify: bool,
        scratch: &mut Scratch,
    ) -> Result<f64> {
        match self {
            Self::Dsl(plan) => plan.score_prepared(gear, panel, verify, scratch),
            Self::Panel(_, g) => Ok(g.metric.read(panel)),
            Self::Common(_, g) => g.score(panel),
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

#[derive(Clone, Copy)]
pub(super) enum Rank<'a> {
    Monotone(&'a Plan),
    Interval(&'a Objective),
}

impl Objective {
    // Preserve the cheap one-endpoint path for the proven monotone subset.
    // Intervals also support non-monotone formulas and conversion effects.
    pub(super) fn rank(&self, built_in: bool) -> Option<Rank<'_>> {
        match self {
            Self::Dsl(plan) if plan.supports_damage_bound() && plan.base().supports_damage_bounds() => {
                Some(Rank::Monotone(plan))
            }
            // Both DSL entry points carry the same compiled operations. The
            // interval proof checks every state and every eager expression.
            Self::Dsl(plan) => plan.supports_ranges(built_in).then_some(Rank::Interval(self)),
            Self::Panel(base, _) if base.supports_panel_bounds() => None,
            _ if built_in && self.base().supports_interval_bounds() => Some(Rank::Interval(self)),
            _ => None,
        }
    }

    pub(super) fn range_upper(
        &self, low: &[&Piece], high: &[&Piece], lo: &Panel, hi: &Panel, scratch: &mut Scratch,
    ) -> Option<f64> {
        match self {
            Self::Dsl(plan) => plan.range_upper(low, high, lo, hi, scratch),
            Self::Common(_, goal) => Some(goal.range(lo, hi)?.1),
            Self::Panel(_, goal) => Some(if self.ascending() {
                -goal.metric.read(lo)
            } else {
                goal.metric.read(hi)
            }),
        }
    }
}

impl Rank<'_> {
    pub(super) fn features(self) -> Vec<Stat> {
        use Stat::*;
        let mut stats = Vec::new();
        let mut add = |key| match key {
            HP => stats.extend([HPFixed, HPPercentage]),
            ATK => stats.extend([ATKFixed, ATKPercentage]),
            DEF => stats.extend([DEFFixed, DEFPercentage]),
            ReactionMastery => stats.push(ElementalMastery),
            other => stats.push(other),
        };
        match self {
            Self::Monotone(plan) => plan.damage_inputs(&mut add),
            Self::Interval(obj) => {
                match obj {
                    Objective::Dsl(plan) => plan.damage_inputs(&mut add),
                    Objective::Panel(base, goal) => {
                        base.conversion_inputs().for_each(&mut add);
                        add(goal.metric.stat());
                    }
                    Objective::Common(base, goal) => {
                        base.conversion_inputs().for_each(&mut add);
                        goal.damage_inputs(&mut add);
                    }
                }
            }
        }
        stats
    }

    /// Preflight all eager nodes before any search reordering. Synthetic
    /// corners are never evidence of an input error in a real candidate.
    pub(super) fn certified(self, low: &[&Piece], high: &[&Piece], scratch: &mut Scratch) -> bool {
        match self {
            Self::Monotone(plan) => {
                let Ok(lo) = plan.base().equip(low, None) else { return false; };
                let Ok(hi) = plan.base().equip(high, None) else { return false; };
                plan.monotone_at(&lo) && plan.damage_upper(&hi, scratch).is_ok()
            }
            Self::Interval(obj) => {
                let Some([lo, hi]) = obj.base().equip_bounds(low, high) else { return false; };
                obj.range_upper(low, high, &lo, &hi, scratch).is_some_and(f64::is_finite)
            }
        }
    }
}
