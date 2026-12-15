use crate::{
    dsl::{Plan, Scratch},
    error::finite,
    input::{Artifact, Input},
    panel::{affix, pieces, Piece},
    Failure, Result,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{cmp::Ordering, collections::BinaryHeap, time::Instant};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Row {
    pub ids: [u64; 5],
    pub value: f64,
}

// The greatest row in the heap is the first one to evict. Equal scores are
// always ordered by flower, feather, sands, goblet and circlet identifier.
impl Eq for Row {}
impl Ord for Row {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .value
            .partial_cmp(&self.value)
            .expect("finite score")
            .then_with(|| self.ids.cmp(&other.ids))
    }
}
impl PartialOrd for Row {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn search(
    input: &Input,
    source: &str,
    inventory: &[Artifact],
    limit: usize,
    verify: bool,
) -> Result<Value> {
    let started = Instant::now();
    if limit == 0 {
        return Err(Failure::new(
            "input",
            "limit",
            "expected a positive result count",
        ));
    }
    let plan = Plan::compile(input, source)?;
    plan.require_target()?;
    let gear = pieces(inventory).map_err(|e| e.at("inventory"))?;
    let mut pools: [Vec<&Piece>; 5] = std::array::from_fn(|_| Vec::new());
    for item in &gear {
        pools[item.slot as usize].push(item);
    }
    let total = pools
        .iter()
        .try_fold(1usize, |total, pool| total.checked_mul(pool.len()))
        .ok_or_else(|| Failure::new("search", "inventory", "candidate count overflow"))?;
    let prepared = started.elapsed();
    let mut best = BinaryHeap::new();
    let mut scratch = Scratch::default();
    let mut evaluated = 0;
    let start = Instant::now();
    for index in 0..total {
        let mut cursor = index;
        let candidate = std::array::from_fn::<_, 5, _>(|i| {
            let slot = &pools[i];
            let piece = slot[cursor % slot.len()];
            cursor /= slot.len();
            piece
        });
        let ids = candidate.map(|a| a.id);
        let value = plan
            .score(&candidate, None, verify, &mut scratch)
            .map_err(|e| e.at(format!("candidate{ids:?}")))?;
        evaluated += 1;
        let row = Row { ids, value };
        if best.len() < limit {
            best.push(row);
        } else if row < *best.peek().unwrap() {
            *best.peek_mut().unwrap() = row;
        }
    }
    let elapsed = start.elapsed();
    Ok(
        json!({"complete":evaluated==total,"evaluated":evaluated,"candidates":total,
        "verified":if verify{evaluated}else{0},"rows":best.into_sorted_vec(),
        "prepare_us":prepared.as_micros(),"evaluate_us":elapsed.as_micros()}),
    )
}

pub fn gain(input: &Input, source: &str, stat: &str, step: f64, count: usize) -> Result<Value> {
    let key = affix(stat)?;
    let plan = Plan::compile(input, source)?;
    plan.require_target()?;
    let gear = pieces(&input.artifacts)?;
    let selected: Vec<_> = gear.iter().collect();
    let mut scratch = Scratch::default();
    let base = plan.score(&selected, None, true, &mut scratch)?;
    let mut points = Vec::new();
    for n in 1..=count {
        let amount = finite("gain", "amount", step * n as f64)?;
        let value = plan.score(&selected, Some((key, amount)), true, &mut scratch)?;
        let delta = finite("gain", "delta", value - base)?;
        let relative = if base == 0. {
            None
        } else {
            Some(finite("gain", "relative", delta / base)?)
        };
        points.push(json!({"amount":amount,"value":value,"delta":delta,"relative":relative}));
    }
    Ok(json!({"base":base,"stat":stat,"points":points}))
}
