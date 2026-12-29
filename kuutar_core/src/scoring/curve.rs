use super::*;
use crate::{
    input::Slot,
    panel::{affix, pieces, Stat},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Curve {
    input: Input,
    skill: Skill,
    reaction: String,
    infusion: Option<Element>,
    options: Options,
}

#[derive(Deserialize, Default, Copy, Clone)]
#[serde(rename_all = "lowercase")]
enum Tier {
    #[default]
    Average,
    Max,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Options {
    stats: Vec<String>,
    #[serde(default)]
    tier: Tier,
    #[serde(default = "full_budget")]
    max_rolls: usize,
}

fn full_budget() -> usize {
    20
}

/// Ten independent one-stat series in the saved panel's field order.
/// Use all ten increments to decide whether a series has an effect. A
/// single large probe misses gated and non-monotonic target functions.
pub(crate) fn bonus_per_stat(input: &Input, goal: &Value) -> Result<Value> {
    use crate::{dsl::Scratch, search::Objective};
    let objective = Objective::compile(input, None, Some(goal))?;
    let items = pieces(&input.artifacts)?;
    let gear = items.iter().collect::<Vec<_>>();
    let mut scratch = Scratch::default();
    let baseline = objective.exact(&gear, None, &mut scratch)?;
    if baseline == 0. {
        return Err(Failure::new(
            "gain",
            "baseline",
            "基准值为零，无法计算百分比收益",
        ));
    }
    let mut series = json!({});
    for (key, field) in [
        ("ATKFixed", "atk"),
        ("ATKPercentage", "atk_percentage"),
        ("DEFFixed", "def"),
        ("DEFPercentage", "def_percentage"),
        ("HPFixed", "hp"),
        ("HPPercentage", "hp_percentage"),
        ("CriticalRate", "critical_rate"),
        ("CriticalDamage", "critical_damage"),
        ("Recharge", "recharge"),
        ("ElementalMastery", "elemental_mastery"),
    ] {
        let (stat, amount) = roll(key, Tier::Max)?;
        let mut points = Vec::with_capacity(10);
        for i in 1..=10 {
            let value = objective.exact(&gear, Some((stat, amount * i as f64)), &mut scratch)?;
            points.push(crate::error::finite(
                "gain",
                field,
                (value - baseline) / baseline,
            )?);
        }
        if points.iter().all(|&p| p == 0.) {
            points.clear()
        }
        series[field] = json!(points);
    }
    Ok(series)
}

// The gain curve uses displayed roll values, unlike the legal substat
// histories for dynamic scoring which sum unrounded tiers first.
fn roll(key: &str, tier: Tier) -> Result<(Stat, f64)> {
    let stat = affix(key)?;
    let values = crate::potential::displayed_rolls(stat)
        .ok_or_else(|| Failure::unsupported("options.stats", key))?;
    let value = match tier {
        Tier::Max => values[3],
        Tier::Average => values.iter().sum::<f64>() / 4.,
    };
    Ok((stat, value))
}

struct Experiment<'a> {
    control: &'a SearchControl<'a>,
    scorer: SkillScore,
    gear: Vec<Piece>,
    initial: usize,
    rolls: Vec<(Stat, f64)>,
    counts: Vec<usize>,
    evaluations: usize,
}

struct Best {
    damage: f64,
    allocation: Vec<usize>,
    panel: Panel,
}
impl Experiment<'_> {
    fn apply_rolls(&mut self, counts: &[usize]) {
        let carrier = &mut self.gear[0].rolls;
        carrier.truncate(self.initial);
        for (&n, &(stat, amount)) in counts.iter().zip(&self.rolls) {
            if n > 0 {
                carrier.push((stat, amount * n as f64));
            }
        }
    }

    fn visit(&mut self, index: usize, remaining: usize, best: &mut Option<Best>) -> Result<bool> {
        if self.control.cancelled.load(Ordering::Acquire) {
            return Ok(false);
        }
        if index + 1 < self.counts.len() {
            for n in 0..=remaining {
                self.counts[index] = n;
                if !self.visit(index + 1, remaining - n, best)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        self.counts[index] = remaining;
        self.apply_rolls(&self.counts.clone());
        let (damage, panel) = self
            .scorer
            .evaluate(&self.gear.iter().collect::<Vec<_>>())?;
        self.evaluations += 1;
        if !damage.is_finite() || damage < 0. {
            return Err(Failure::new(
                "curve",
                "damage",
                format!("invalid value {damage} at {:?}", self.counts),
            ));
        }
        if best.as_ref().is_none_or(|b| damage > b.damage) {
            *best = Some(Best {
                damage,
                panel,
                allocation: self.counts.clone(),
            });
        }
        Ok(true)
    }
}

impl Curve {
    pub(crate) fn run(&self, control: &SearchControl<'_>) -> Result<Value> {
        let opts = &self.options;
        if !(1..=20).contains(&opts.max_rolls) {
            return Err(Failure::new(
                "input",
                "options.maxRolls",
                "词条预算须为 1～20 的整数",
            ));
        }
        if opts.stats.is_empty()
            || opts
                .stats
                .iter()
                .enumerate()
                .any(|(i, key)| opts.stats[..i].contains(key))
        {
            return Err(Failure::new(
                "input",
                "options.stats",
                "请至少选择一种有效属性，且不能重复",
            ));
        }
        let rolls = opts
            .stats
            .iter()
            .map(|s| roll(s, opts.tier))
            .collect::<Result<Vec<_>>>()?;
        let candidates = (1..=rolls.len()).fold(1, |n, i| n * (opts.max_rolls + i) / i);
        if candidates > 1_000_000 {
            return Err(Failure::new(
                "input",
                "options.stats",
                "组合超过 100 万，请减少参与分配的属性；计算不会截断搜索",
            ));
        }
        let scorer = SkillScore::bind(&self.input, &self.skill, &self.reaction, self.infusion)?;
        let mut gear = pieces(&self.input.artifacts)?;
        if gear.is_empty() {
            gear.push(Piece {
                id: 0,
                slot: Slot::Flower,
                set: "Empty".into(),
                rolls: Vec::new(),
            });
        }
        let mut experiment = Experiment {
            control,
            scorer,
            initial: gear[0].rolls.len(),
            gear,
            counts: vec![0; rolls.len()],
            rolls,
            evaluations: 0,
        };
        let mut points = Vec::new();
        let bounds = Default::default();
        let card = crate::roster::ranges::Ranges::prepare(&self.input, &bounds)?;
        let mut baseline = None;
        let mut previous = None;
        for budget in 0..=opts.max_rolls {
            let mut best = None;
            if !experiment.visit(0, budget, &mut best)? {
                break;
            }
            let Best {
                damage,
                allocation,
                panel,
            } = best.expect("each budget has an allocation");
            let start = *baseline.get_or_insert(damage);
            // Only project the winning allocation, never the last visited build.
            experiment.apply_rolls(&allocation);
            let game_panel = card.display_totals(&experiment.gear.iter().collect::<Vec<_>>());
            let allocation = opts
                .stats
                .iter()
                .zip(allocation)
                .map(|(key, n)| (key.clone(), json!(n)))
                .collect::<serde_json::Map<_, _>>();
            let point = json!({"rolls":budget,"damage":damage,"gain":(start>0.).then(||damage/start-1.),
                "marginal":damage-previous.unwrap_or(damage),"allocation":allocation,
                "panel":totals(&panel),"game_panel":game_panel});
            let evaluated = experiment.evaluations;
            (control.progress)(SearchProgress {
                candidates,
                evaluated,
                covered: evaluated,
                complete: evaluated == candidates,
                detail: Some(Box::new(json!({"point":point,"evaluations":evaluated}))),
                ..Default::default()
            });
            points.push(point);
            previous = Some(damage);
        }
        let complete = experiment.evaluations == candidates;
        Ok(
            json!({"points":points,"baseline":baseline,"evaluations":experiment.evaluations,"complete":complete,"cancelled":!complete}),
        )
    }
}
