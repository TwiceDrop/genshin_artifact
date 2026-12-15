//! The five equipped pieces have only 32 coalitions. Their values give
//! the exact Shapley attribution as well as all five leave-one-out baselines.
use super::{
    evaluator::{Measurements, Target},
    optimizer::{Basis, Search, Settings},
    rolls::History,
    *,
};
use crate::{input::Artifact, search::filters::Constraints};
use std::time::Instant;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dynamic {
    input: Input,
    basis: Basis,
    objective: Target,
    sets: Vec<String>,
    #[serde(default)]
    constraints: Constraints,
    #[serde(default)]
    search: Settings,
    candidates: Option<Vec<Artifact>>,
}

struct Attribution {
    values: [f64; 32],
    contributions: [f64; 5],
}
impl Attribution {
    fn compute(current: &[Artifact], basis: Basis, eval: &mut Measurements<'_>) -> Result<Self> {
        let mut values = [0.; 32];
        for (mask, score) in values.iter_mut().enumerate() {
            let build = current
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    if mask & (1 << i) != 0 {
                        Some(a.clone())
                    } else if basis == Basis::A {
                        let mut copy = a.clone();
                        copy.sub_stats.clear();
                        Some(copy)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            *score = eval.measure(&build)?.damage;
        }
        // k!(4-k)!/5! in the original slot order.
        let weights = [0.2, 0.05, 1. / 30., 0.05, 0.2];
        let contributions = std::array::from_fn(|i| {
            let bit = 1 << i;
            (0usize..32)
                .filter(|mask| mask & bit == 0)
                .map(|mask| {
                    weights[mask.count_ones() as usize] * (values[mask | bit] - values[mask])
                })
                .sum()
        });
        Ok(Self {
            values,
            contributions,
        })
    }
}

fn normalized(increment: f64, available: f64) -> Option<f64> {
    (available > 0.).then(|| 350. * increment / available)
}

impl Dynamic {
    pub(crate) fn run(&self, control: &SearchControl<'_>) -> Result<Value> {
        let mut eval = Measurements::new(&self.input, &self.objective, &self.constraints, control)?;
        match self.analyze(&mut eval) {
            Err(e) if e.stage == "cancelled" => {
                Ok(json!({"cancelled":true,"evaluations":eval.evaluations}))
            }
            result => result,
        }
    }
    fn analyze(&self, eval: &mut Measurements<'_>) -> Result<Value> {
        let start = Instant::now();
        let mut current = self.input.artifacts.clone();
        current.sort_by_key(|a| a.slot);
        if current.len() != 5 || current.windows(2).any(|a| a[0].slot == a[1].slot) {
            return Err(Failure::new(
                "input",
                "artifacts",
                "动态评分需要五个不同部位的完整配装",
            ));
        }
        for (index, item) in current.iter_mut().enumerate() {
            item.id = index as u64 + 1;
        }
        let histories = current
            .iter()
            .map(History::infer)
            .collect::<Result<Vec<_>>>()?;
        let search = Search {
            sets: &self.sets,
            mode: &self.constraints.set_mode,
            basis: self.basis,
            settings: &self.search,
            current: &current,
            histories,
        };
        let actual = eval.measure(&current)?;
        let time = Instant::now();
        let reference = search.reference(eval)?;
        let reference_ms = time.elapsed().as_secs_f64() * 1000.;
        let feasible = reference.value.violation == 0. && search.matches(&reference.build);
        let best = reference.value.damage;
        let damage = actual.damage;
        let attribution = Attribution::compute(&current, self.basis, eval)?;
        let baseline = attribution.values[0];
        let available = best - baseline;
        if let Some(items) = &self.candidates {
            let mut rows = Vec::with_capacity(items.len());
            for candidate in items {
                History::infer(candidate)?;
                let i = candidate.slot as usize;
                let original = &current[i];
                let comparable = self.basis == Basis::B
                    || (original.set_name == candidate.set_name
                        && original.main_stat == candidate.main_stat);
                let mut build = current.clone();
                build[i] = candidate.clone();
                let value = eval.measure(&build)?;
                rows.push(json!({"id":candidate.id,"slot":candidate.slot,"damage":value.damage,"gain":value.damage-damage,
                    "comparable":comparable,"score":if feasible&&comparable{normalized(value.damage-baseline,available)}else{None},
                    "feasible":value.violation==0.&&search.matches(&build)}));
            }
            return Ok(
                json!({"rows":rows,"referenceDamage":best,"referenceFeasible":feasible,"cancelled":false}),
            );
        }

        let mut rows = vec![];
        let mut quality = Some(0.);
        for (i, item) in current.iter().enumerate() {
            eval.progress(json!({"stage":"replacement","basis":self.basis,"slot":i+1}));
            let replacement = search.replacement(i, &reference, eval)?;
            let value = replacement.value.damage;
            let eligible = replacement.value.violation == 0. && search.matches(&replacement.build);
            let without = attribution.values[31 ^ (1 << i)];
            let increment = damage - without;
            let denominator = value.max(damage) - without;
            let score = (eligible && denominator > 0. && increment >= 0.)
                .then(|| 70. * increment / denominator);
            quality = quality.zip(score).map(|(total, s)| total + s);
            let contribution = attribution.contributions[i];
            rows.push(json!({"slot":item.slot,"score":score,"increment":increment,"denominator":denominator,
                "replacementGain":value-damage,"replacementPercent":(damage>0.).then(||value/damage-1.),
                "shapleyDamage":contribution,"shapleyPoints":if feasible{normalized(contribution,available)}else{None},
                "replacement":replacement.build[i],"replacementFeasible":eligible,"baseline":without,"referenceDamage":value}));
        }
        let total: f64 = attribution.contributions.iter().sum();
        let current_panel = eval.panel(&current)?;
        let reference_panel = eval.panel(&reference.build)?;
        Ok(json!({
            "version":"damage-increment/3","scope":"personal-damage","basis":self.basis,"cancelled":false,
            "score":if feasible{normalized(damage-baseline,available)}else{None},
            "qualityTotal":quality,"currentDamage":damage,"baselineDamage":baseline,"referenceDamage":best,
            "gainToReference":best-damage,"improvement":(damage>0.).then(||best/damage-1.),
            "currentFeasible":actual.violation==0.&&search.matches(&current),
            "referenceFeasible":feasible,"reference":search.describe(&reference),"rows":rows,
            "attribution":{"baseline":baseline,"damage":damage,"contributions":attribution.contributions,
                "residual":damage-baseline-total},
            "currentPanel":current_panel,"referencePanel":reference_panel,
            "timing":{"referenceMs":reference_ms,"totalMs":start.elapsed().as_secs_f64()*1000.,
                "evaluations":eval.evaluations,"referenceCacheHit":false,"resultCacheHit":false}
        }))
    }
}
