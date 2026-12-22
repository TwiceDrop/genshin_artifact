use super::{
    evaluator::{Measurement, Measurements},
    rolls::History,
    *,
};
use crate::{input::Artifact, search::filters::SetMode};
use serde::Serialize;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    starts: Option<usize>,
    passes: Option<usize>,
    finalists: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(super) enum Basis {
    A,
    B,
}

#[derive(Serialize)]
pub(super) struct Solution {
    pub pieces: Vec<History>,
    pub build: Vec<Artifact>,
    #[serde(flatten)]
    pub value: Measurement,
    converged: bool,
}

impl Solution {
    fn improve(
        &mut self,
        eval: &mut Measurements<'_>,
        basis: Basis,
        passes: usize,
        indices: &[usize],
        progress: Option<(usize, usize)>,
    ) -> Result<()> {
        for pass in 1..=passes {
            let mut changed = false;
            for &i in indices {
                let mut best = None;
                let mut value = self.value;
                let current = self.build[i].clone();
                self.pieces[i].visit_neighbors(basis == Basis::B, |next| {
                    self.build[i] = next.build(i);
                    let attempt = eval.measure(&self.build)?;
                    if attempt.compare(&value).is_lt() {
                        best = Some(next);
                        value = attempt;
                    }
                    Ok(())
                })?;
                if let Some(piece) = best {
                    self.build[i] = piece.build(i);
                    self.pieces[i] = piece;
                    self.value = value;
                    changed = true;
                } else {
                    self.build[i] = current;
                }
            }
            if let Some((start, starts)) = progress {
                eval.progress(
                    json!({"stage":"reference","basis":basis,"start":start,"starts":starts,
                    "pass":pass,"damage":self.value.damage,"violation":self.value.violation}),
                );
            }
            if !changed {
                self.converged = true;
                break;
            }
        }
        Ok(())
    }

    fn retain(self, best: &mut Option<Self>) {
        if best
            .as_ref()
            .is_none_or(|b| self.value.compare(&b.value).is_lt())
        {
            *best = Some(self)
        }
    }
}

fn unique_sets(current: &[Artifact]) -> Vec<&str> {
    let mut names = vec![];
    for item in current {
        let name = item.set_name.as_str();
        if !names.contains(&name) {
            names.push(name)
        }
    }
    names
}

fn patterns<'a>(sets: &'a [String], mode: &'a SetMode) -> Vec<[&'a str; 5]> {
    match mode {
        SetMode::Set4(a) => return vec![[a; 5]],
        SetMode::Set22([a, b]) => return vec![[a, a, b, b, a]],
        _ => (),
    }
    let mut result: Vec<_> = sets.iter().map(|s| [s.as_str(); 5]).collect();
    for (i, a) in sets.iter().enumerate() {
        for b in &sets[i + 1..] {
            result.push([a, a, b, b, a]);
        }
    }
    if sets.len() >= 4 {
        for a in sets {
            let others: Vec<_> = sets.iter().filter(|b| *b != a).take(3).collect();
            if let [b, c, d] = others.as_slice() {
                result.push([a, a, b, c, d]);
            }
        }
    }
    if sets.len() >= 5 {
        result.push(std::array::from_fn(|i| sets[i].as_str()));
    }
    if let SetMode::Set2(name) = mode {
        result.retain(|p| p.iter().filter(|&&s| s == name).count() >= 2);
    }
    if let SetMode::Selection(selection) = mode {
        result.retain(|p| selection.reachable(p.iter().copied(), 0));
    }
    result
}

pub(super) struct Search<'a> {
    pub sets: &'a [String],
    pub mode: &'a SetMode,
    pub basis: Basis,
    pub settings: &'a Settings,
    pub current: &'a [Artifact],
    pub histories: Vec<History>,
}

impl Search<'_> {
    pub fn matches(&self, items: &[Artifact]) -> bool {
        if self.basis == Basis::A {
            return true;
        }
        match self.mode {
            SetMode::Selection(selection) => {
                selection.reachable(items.iter().map(|a| a.set_name.as_str()), 0)
            }
            mode => mode.reachable(std::array::from_fn(|i| mode.mask(&items[i].set_name))),
        }
    }

    pub fn reference(&self, eval: &mut Measurements<'_>) -> Result<Solution> {
        let starts = self.settings.starts.unwrap_or(3);
        let mut seeds = Vec::new();
        for n in 0..starts {
            seeds.push(
                self.current
                    .iter()
                    .enumerate()
                    .map(|(i, a)| History::seed(a, n * 3 + i, if n == 1 { 3 } else { 4 }))
                    .collect::<Vec<_>>(),
            );
        }
        if self.basis == Basis::B {
            let base = seeds
                .first()
                .ok_or_else(|| Failure::unsupported("search.starts", 0))?;
            let mut ranked = Vec::new();
            for pattern in patterns(self.sets, self.mode) {
                let mut pieces = base.clone();
                for (piece, set) in pieces.iter_mut().zip(pattern) {
                    piece.set_name = set.to_owned();
                }
                let build: Vec<_> = pieces.iter().enumerate().map(|(i, p)| p.build(i)).collect();
                ranked.push((eval.measure(&build)?, pieces));
            }
            // The score tie rule uses a tolerance. Select stable finalists in
            // encounter order without assuming it defines a total ordering.
            for _ in 0..self.settings.finalists.unwrap_or(3).min(ranked.len()) {
                let mut i = 0;
                for j in 1..ranked.len() {
                    if ranked[j].0.compare(&ranked[i].0).is_lt() {
                        i = j;
                    }
                }
                seeds.push(ranked.remove(i).1);
            }
        }
        let count = seeds.len();
        let mut best = None;
        for (i, pieces) in seeds.into_iter().enumerate() {
            let build: Vec<_> = pieces.iter().enumerate().map(|(i, p)| p.build(i)).collect();
            if !self.matches(&build) {
                continue;
            }
            let value = eval.measure(&build)?;
            let mut candidate = Solution {
                pieces,
                build,
                value,
                converged: false,
            };
            candidate.improve(
                eval,
                self.basis,
                self.settings.passes.unwrap_or(12),
                &[0, 1, 2, 3, 4],
                Some((i + 1, count)),
            )?;
            candidate.retain(&mut best);
        }
        best.ok_or_else(|| {
            Failure::new(
                "dynamic_score",
                "constraints.set_mode",
                "理论参照候选未满足所选套装约束",
            )
        })
    }

    pub fn describe(&self, reference: &Solution) -> Value {
        let mut result = json!(reference);
        result["certified"] = json!(false);
        result["method"] = json!("deterministic-legal-neighborhood");
        result["termination"] = json!(if reference.converged {
            "local-stationary"
        } else {
            "pass-budget"
        });
        result["settings"] = json!({"starts":self.settings.starts.unwrap_or(3),"passes":self.settings.passes.unwrap_or(12),"finalists":self.settings.finalists.unwrap_or(3)});
        result["scope"] = json!({"basis":self.basis,
            "sets":if self.basis==Basis::A{json!(unique_sets(self.current))}else{json!(self.sets)},
            "setMode":if self.basis==Basis::A{json!("fixed")}else{json!(self.mode)},
            "tiers":"all-four","initial":[3,4]});
        result
    }

    pub fn replacement(
        &self,
        index: usize,
        reference: &Solution,
        eval: &mut Measurements<'_>,
    ) -> Result<Solution> {
        let actual = &self.histories[index];
        let recommended = &reference.pieces[index];
        let mut starts = vec![actual.clone(), recommended.clone()];
        if self.basis == Basis::B {
            for name in unique_sets(self.current) {
                if name != actual.set_name && name != recommended.set_name {
                    let mut seed = actual.clone();
                    seed.set_name = name.into();
                    starts.push(seed);
                }
            }
        }
        let baseline = Solution {
            pieces: self.histories.clone(),
            build: self.current.to_vec(),
            value: eval.measure(self.current)?,
            converged: true,
        };
        let mut best = None;
        let eligible = self.matches(self.current);
        if eligible {
            baseline.retain(&mut best);
        }
        for seed in starts {
            let mut pieces = self.histories.clone();
            pieces[index] = seed;
            // Only this slot receives the rounded witness. Keep all four
            // other imported raw values to preserve the equipped comparison.
            let mut build = self.current.to_vec();
            build[index] = pieces[index].build(index);
            if !self.matches(&build) {
                continue;
            }
            let mut item = Solution {
                value: eval.measure(&build)?,
                pieces,
                build,
                converged: false,
            };
            item.improve(
                eval,
                self.basis,
                self.settings.passes.unwrap_or(3),
                &[index],
                None,
            )?;
            item.retain(&mut best);
        }
        if let Some(solution) = best {
            return Ok(solution);
        }
        Ok(Solution {
            pieces: self.histories.clone(),
            build: self.current.to_vec(),
            value: eval.measure(self.current)?,
            converged: false,
        })
    }
}
