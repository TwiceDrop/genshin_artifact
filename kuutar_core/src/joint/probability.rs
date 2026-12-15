use crate::{rotation::Roll, Failure, Result};
use std::collections::HashMap;

/// A report contains the actual rolls reached on that path. Follow the
/// observed suffix in-place and queue only its alternatives. The next
/// report may have different rolls and different probabilities.
pub(crate) fn visit<T>(
    mut evaluate: impl FnMut(&[bool]) -> Result<T>,
    rolls: impl Fn(&T) -> &[Roll],
    mut accept: impl FnMut(f64, T) -> Result<()>,
    stop: impl Fn() -> bool,
) -> Result<bool> {
    let mut todo = vec![(Vec::new(), 1.)];
    'path: while let Some((mut prefix, mut mass)) = todo.pop() {
        if stop() {
            return Ok(false);
        }
        let report = evaluate(&prefix)?;
        let events = rolls(&report);
        let fixed = prefix.len();
        if events.len() < fixed {
            return Err(Failure::new(
                "probability",
                "rolls",
                "path removed an already observed decision",
            ));
        }
        let mut observed = HashMap::new();
        for (index, event) in events.iter().enumerate() {
            let previous = observed.insert(event.key.as_str(), event.taken);
            let p = event.probability;
            if !(0.0..=1.0).contains(&p) {
                return Err(Failure::new(
                    "probability",
                    &event.key,
                    format!("invalid probability {p}"),
                ));
            }
            if index < fixed {
                if prefix[index] != event.taken || previous.is_some_and(|b| b != event.taken) {
                    return Err(Failure::new(
                        "probability",
                        &event.key,
                        "path did not replay the selected decision",
                    ));
                }
                continue;
            }
            // A repeated read of one event has conditional probability
            // exactly zero or one. It must never draw another independent bit.
            let yes = match previous {
                Some(true) => 1.,
                Some(false) => 0.,
                None => p,
            };
            let (keep, other) = if event.taken {
                (yes, 1. - yes)
            } else {
                (1. - yes, yes)
            };
            if other > 0. {
                let mut alternate = prefix.clone();
                alternate.push(!event.taken);
                todo.push((alternate, mass * other));
            }
            if keep == 0. {
                continue 'path;
            }
            mass *= keep;
            prefix.push(event.taken);
        }
        accept(mass, report)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(key: &str, index: usize, bits: &[bool], probability: f64) -> Roll {
        Roll {
            key: key.into(),
            taken: bits.get(index).is_some_and(|&b| b),
            probability,
        }
    }

    #[test]
    fn repeated_reads_are_correlated_and_the_second_draw_exists_only_after_a_refund() {
        let mut outcomes = Vec::new();
        let complete = visit(
            |bits| {
                let first = sample("refund", 0, bits, 0.34);
                let mut events = vec![first.clone(), sample("refund", 1, bits, 0.34)];
                if first.taken {
                    events.push(sample("new pulse", 2, bits, 0.25));
                }
                Ok(events)
            },
            |events| events,
            |weight, events| {
                assert_eq!(events[0].taken, events[1].taken);
                let hits = 1
                    + usize::from(events[0].taken)
                    + usize::from(events.get(2).is_some_and(|r| r.taken));
                outcomes.push((hits, weight));
                Ok(())
            },
            || false,
        )
        .unwrap();
        assert!(complete);
        assert_eq!(outcomes.len(), 3);
        for ((hits, weight), (n, p)) in
            outcomes
                .into_iter()
                .zip([(1, 0.66), (2, 0.255), (3, 0.085)])
        {
            assert_eq!(hits, n);
            assert!((weight - p).abs() < 1e-14);
        }
    }

    #[test]
    fn a_candidate_changes_later_probabilities_without_reusing_another_builds_weights() {
        for (p, q) in [(0., 1.), (1., 0.), (0.3, 0.4), (0.72, 0.123)] {
            let mut expected = 0.;
            let mut sum = 0.;
            visit(
                |bits| {
                    let a = sample("A", 0, bits, p);
                    let b = sample("B", 1, bits, if a.taken { q } else { 1. - q });
                    Ok(vec![a, b])
                },
                |rolls| rolls,
                |weight, rolls| {
                    let v = match (rolls[0].taken, rolls[1].taken) {
                        (true, true) => 17.,
                        (true, false) => 7.,
                        (false, true) => -2.,
                        (false, false) => 1.,
                    };
                    sum += weight;
                    expected += weight * v;
                    Ok(())
                },
                || false,
            )
            .unwrap();
            let explicit = p * (q * 17. + (1. - q) * 7.) + (1. - p) * ((1. - q) * (-2.) + q);
            assert!((sum - 1.).abs() < 1e-14);
            assert!((expected - explicit).abs() < 1e-14);
        }
    }
}
