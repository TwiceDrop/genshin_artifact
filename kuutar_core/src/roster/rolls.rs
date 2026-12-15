//! Recover the possible raw sums behind a displayed line. The full artifact
//! must have a common upgrade history across all of its lines. Keep tier
//! insertion order as the public tie-breaker for equally close panel values.
use super::*;
use std::collections::HashSet;

type Choices = Vec<(usize, Vec<f64>)>;
type Lookup = BTreeMap<i64, Choices>;
struct Sums {
    precision: f64,
    by_display: Lookup,
}

impl Sums {
    fn from_tiers(key: &str, tiers: &[f64]) -> Self {
        let (unit, precision) = if matches!(
            key,
            "HPFixed" | "ATKFixed" | "DEFFixed" | "ElementalMastery"
        ) {
            (100_i64, 1_i64)
        } else {
            (10000, 1000)
        };
        let increments = tiers
            .iter()
            .map(|x| (x * unit as f64).round() as i64)
            .collect::<Vec<_>>();
        let mut by_display = Lookup::new();
        let mut sums = vec![0];
        for count in 1..=6 {
            let mut next = Vec::new();
            for &value in &sums {
                for &delta in &increments {
                    let n = value + delta;
                    if !next.contains(&n) {
                        next.push(n);
                    }
                }
            }
            for &n in &next {
                let shown = (n * precision + unit / 2) / unit;
                let choices = by_display.entry(shown).or_default();
                if choices.last().is_none_or(|(k, _)| *k != count) {
                    choices.push((count, Vec::new()));
                }
                choices.last_mut().unwrap().1.push(n as f64 / unit as f64);
            }
            sums = next;
        }
        Sums {
            precision: precision as f64,
            by_display,
        }
    }

    fn options(&self, shown: f64, max: usize) -> Choices {
        let scaled = (shown * self.precision).round();
        let same = |x: f64| (shown - x).abs() <= 8. * f64::EPSILON * x.abs();
        let printed = same(scaled / self.precision);
        let mut choices = Vec::new();
        for (count, amounts) in self.by_display.get(&(scaled as i64)).into_iter().flatten() {
            if *count > max {
                continue;
            }
            let values = amounts
                .iter()
                .copied()
                .filter(|&v| printed || same(v))
                .collect::<Vec<_>>();
            if !values.is_empty() {
                choices.push((*count, values));
            }
        }
        choices
    }
}

fn options(item: &Artifact, key: &str, value: f64) -> Result<Choices> {
    static INDEX: OnceLock<BTreeMap<u8, Table<Sums>>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        catalog()
            .tiers
            .iter()
            .map(|(&star, tiers)| {
                (
                    star,
                    tiers
                        .iter()
                        .map(|(k, t)| (k.clone(), Sums::from_tiers(k, t)))
                        .collect(),
                )
            })
            .collect()
    });
    let table = item
        .star
        .and_then(|star| index.get(&star))
        .ok_or_else(|| Failure::unsupported("star", json!(item.star)))?;
    let row = table
        .get(key)
        .ok_or_else(|| Failure::unsupported("sub_stats", key))?;
    let level = item
        .level
        .ok_or_else(|| Failure::unsupported("level", "missing"))?;
    Ok(row.options(value, (level as usize) / 4 + 1))
}

pub(super) fn unique(item: &Artifact, key: &str, shown: f64) -> Result<f64> {
    let choices = options(item, key, shown)?;
    let mut sums = choices.into_iter().flat_map(|(_, v)| v);
    match sums.next() {
        Some(value) if sums.all(|v| v == value) => Ok(value),
        _ => Ok(shown),
    }
}

#[derive(Clone)]
struct Line {
    key: &'static str,
    factor: f64,
    sums: Vec<f64>,
}
type History = Vec<Line>;

fn histories(item: &Artifact, panel: &panel::Panel) -> Result<Vec<History>> {
    let star = item
        .star
        .ok_or_else(|| Failure::unsupported("star", "missing"))? as usize;
    let steps = item
        .level
        .ok_or_else(|| Failure::unsupported("level", "missing"))? as usize
        / 4;
    let mut candidates = vec![(0, History::new())];
    for (key, shown) in &item.sub_stats {
        let choices = options(item, key, *shown)?;
        let (key, factor) = panel.substat(key)?;
        let mut next = Vec::new();
        for (used, history) in candidates {
            for (n, sums) in &choices {
                if used + n >= star + steps {
                    continue;
                }
                let mut lines = history.clone();
                lines.push(Line {
                    key,
                    factor,
                    sums: sums.clone(),
                });
                next.push((used + n, lines));
            }
        }
        candidates = next;
    }
    Ok(candidates
        .into_iter()
        .filter_map(|(n, lines)| {
            let legal = [1, 2]
                .into_iter()
                .filter_map(|k| star.checked_sub(k))
                .any(|initial| initial + steps == n);
            (legal && n.min(4) == lines.len()).then_some(lines)
        })
        .collect())
}

struct Target<'a> {
    key: &'a str,
    total: f64,
    percent: bool,
    wanted: Option<f64>,
}
impl Target<'_> {
    fn nearest(&self, histories: &[&History]) -> (f64, String) {
        let mut sums = vec![self.total];
        for line in histories
            .iter()
            .flat_map(|h| h.iter())
            .filter(|line| line.key == self.key)
        {
            let mut next = Vec::new();
            let mut seen = HashSet::new();
            for sum in sums {
                for &value in &line.sums {
                    let amount = sum + line.factor * value;
                    if seen.insert(amount.to_bits()) {
                        next.push(amount);
                    }
                }
            }
            sums = next;
        }
        let (mut distance, mut nearest) = (f64::INFINITY, 0_i64);
        for sum in sums {
            let raw = if self.percent { sum * 1000. } else { sum };
            let shown = (raw + 8. * f64::EPSILON * raw.abs()).round();
            let gap = self.wanted.map_or(0., |w| (w - shown).abs());
            if gap < distance {
                distance = gap;
                nearest = shown as i64;
                if gap == 0. {
                    break;
                }
            }
        }
        (
            distance,
            if self.percent {
                format!("{:.1}", nearest as f64 / 10.)
            } else {
                nearest.to_string()
            },
        )
    }
}

struct Best {
    misses: usize,
    distance: f64,
    values: Value,
}
fn combine<'a>(
    remaining: &'a [Vec<History>],
    chosen: &mut Vec<&'a History>,
    targets: &[Target<'_>],
    best: &mut Option<Best>,
) {
    if let Some((first, rest)) = remaining.split_first() {
        for history in first {
            chosen.push(history);
            combine(rest, chosen, targets, best);
            chosen.pop();
            if best.as_ref().is_some_and(|b| b.misses == 0) {
                break;
            }
        }
        return;
    }
    let mut candidate = Best {
        misses: 0,
        distance: 0.,
        values: json!({}),
    };
    for t in targets {
        let (gap, printed) = t.nearest(chosen);
        candidate.misses += usize::from(gap != 0.);
        candidate.distance += gap;
        candidate.values[t.key] = Value::String(printed);
    }
    if best
        .as_ref()
        .is_none_or(|b| (candidate.misses, candidate.distance) < (b.misses, b.distance))
    {
        *best = Some(candidate);
    }
}

pub(super) fn compare(gear: &Equipment, observed: &Table<Option<f64>>) -> Result<Value> {
    let panel = panel::build(gear, None, panel::Subs::Omit)?;
    let mut pieces = Vec::new();
    for (index, item) in gear.artifacts.iter().enumerate() {
        let rows = histories(item, &panel).map_err(|e| e.at(format!("artifacts[{index}]")))?;
        if rows.is_empty() {
            return Err(Failure::new(
                "roster",
                format!("artifacts[{index}].sub_stats"),
                format!("请核对圣遗物副词条（第 {} 件）", index + 1),
            ));
        }
        pieces.push(rows);
    }
    let mut targets = Vec::new();
    for (key, observed) in observed {
        let percent = matches!(key.as_str(), "critical" | "critical_damage" | "recharge");
        let wanted = observed.map(|n| {
            let n = if percent { n * 10. } else { n };
            if n - n.floor() >= 0.5 {
                n.ceil()
            } else {
                n.floor()
            }
        });
        targets.push(Target {
            key,
            total: panel.total(key)?,
            percent,
            wanted,
        });
    }
    let mut best = None;
    combine(&pieces, &mut Vec::new(), &targets, &mut best);
    Ok(best.expect("one or more histories per artifact").values)
}
