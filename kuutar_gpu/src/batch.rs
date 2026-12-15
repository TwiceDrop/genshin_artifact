use super::{
    d3d::{self, Device, Kernel},
    error, Adapter, Request,
};
use kuutar_core::{
    numeric::{Candidate, Factors, JointScorer, Summary, Term},
    special::Damage,
    timeline::Position,
    Result, SearchControl, SearchProgress,
};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    mem::{size_of, size_of_val},
    time::Instant,
};

type Ids = [[u64; 5]; 4];
type PackedTerm = [f64; 14];
type PackedHit = [f64; 4];
type Weighted = [f64; 14];
type PackedSummary = [f64; 16];

/// Same dispatch size as the existing desktop team scorer.
const BATCH_SIZE: usize = 128;

pub struct Gpu {
    device: Device,
    contacts: Kernel,
    paths: Kernel,
    summaries: Kernel,
}

#[derive(Debug, Serialize)]
pub struct Hit {
    pub at: Position,
    pub role: usize,
    pub target: usize,
    pub damage: Damage,
}

#[derive(Debug, Serialize)]
pub struct Path {
    pub weight: f64,
    pub duration: f64,
    pub hits: Vec<Hit>,
}

#[derive(Debug, Serialize)]
pub struct Row {
    pub ids: Ids,
    pub contributions: [f64; 4],
    pub critical: [f64; 4],
    pub non_critical: [f64; 4],
    pub damage: f64,
    pub dps: f64,
    pub duration: f64,
    pub probability_mass: f64,
    pub branches: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<Path>>,
}

#[derive(Default, Debug, Serialize)]
pub struct Stats {
    pub elapsed_us: u128,
    pub gpu_and_transfer_us: u128,
    pub dispatch_batches: usize,
    pub paths: usize,
    pub contacts: usize,
    pub hits: usize,
    pub terms: usize,
    pub peak_working_set_bytes: usize,
    pub peak_buffer_bytes: usize,
}

#[derive(Debug, Serialize)]
pub struct Batch {
    pub backend: &'static str,
    pub adapter: Adapter,
    pub candidates: usize,
    pub complete: bool,
    pub cancelled: bool,
    pub stats: Stats,
    pub rows: Vec<Row>,
}

impl Batch {
    fn new(adapter: Adapter, candidates: usize) -> Self {
        Self {
            backend: "rust_cpu_events_d3d11_f64",
            adapter,
            candidates,
            complete: false,
            cancelled: false,
            stats: Stats::default(),
            rows: Vec::new(),
        }
    }

    fn report(&self, control: &SearchControl<'_>) {
        let evaluated = self.rows.len();
        (control.progress)(SearchProgress {
            candidates: self.candidates,
            covered: evaluated,
            evaluated,
            matched: evaluated,
            complete: self.complete,
            cancelled: self.cancelled,
            ..Default::default()
        });
    }
}

/// Layout shared with contact.hlsl, summary.hlsl. Metadata is copied as bits
/// within a word of the same width and never converted to floating point.
fn pair(low: u32, high: u32) -> f64 {
    f64::from_bits(u64::from(low) | (u64::from(high) << 32))
}
fn unpack(x: f64) -> (usize, usize) {
    (x.to_bits() as u32 as usize, (x.to_bits() >> 32) as usize)
}
fn pack(t: &Term) -> PackedTerm {
    match t.factors {
        Factors::Ordinary(p) => [
            p.scaling,
            p.multiplier,
            p.fixed,
            p.bonus,
            p.amplification,
            p.defense,
            p.resistance,
            p.final_multiplier,
            p.critical_rate,
            p.critical_damage,
            0.,
            0.,
            t.weight,
            pair(t.role as u32, 0),
        ],
        Factors::Special {
            base,
            coefficient,
            addend,
            stats: s,
            resistance,
        } => [
            base,
            coefficient,
            addend,
            s.mastery,
            s.base_bonus,
            s.reaction_bonus,
            s.multiplier,
            s.flat,
            s.critical_rate,
            s.critical_damage,
            s.elevation,
            resistance,
            t.weight,
            pair(t.role as u32, 1),
        ],
    }
}

#[derive(Default)]
struct Inputs {
    ids: Vec<Ids>,
    candidates: Vec<[u32; 2]>,
    paths: Vec<[f64; 3]>,
    events: Vec<[u32; 4]>,
    terms: Vec<PackedTerm>,
    hits: u32,
    display: Vec<(Position, usize)>,
}

fn index(n: usize) -> Result<u32> {
    u32::try_from(n).map_err(|_| error("buffer", "32-bit address range exceeded"))
}

impl Inputs {
    fn push(&mut self, c: Candidate, detail: bool) -> Result<()> {
        self.ids.push(c.ids);
        self.candidates
            .push([index(self.paths.len())?, index(c.paths.len())?]);
        for p in c.paths {
            let start = self.hits;
            let base = self.terms.len();
            for e in p.events {
                self.events.push([
                    index(base + e.offset)?,
                    index(e.members)?,
                    index(e.shots)?,
                    self.hits,
                ]);
                self.hits = self
                    .hits
                    .checked_add(index(e.members)?)
                    .ok_or_else(|| error("hits", "index overflow"))?;
                if detail {
                    self.display
                        .extend(std::iter::repeat_n((e.at, e.target), e.members));
                }
            }
            self.paths
                .push([pair(start, self.hits - start), p.weight, p.duration]);
            self.terms.extend(p.terms.iter().map(pack));
        }
        Ok(())
    }

    fn storage_bytes(&self, detail: bool) -> usize {
        let h = (self.hits as usize).max(1) * size_of::<PackedHit>();
        let s = self.candidates.len() * size_of::<PackedSummary>();
        // Readback buffers are sequential. Only one is live at a time.
        size_of_val(self.terms.as_slice())
            + size_of_val(self.events.as_slice())
            + size_of_val(self.paths.as_slice())
            + size_of_val(self.candidates.as_slice())
            + h
            + s
            + self.paths.len() * size_of::<Weighted>()
            + if detail { h.max(s) } else { s }
    }

    fn details(&self, span: [u32; 2], hits: &[PackedHit]) -> Result<Vec<Path>> {
        let start = span[0] as usize;
        let mut output = Vec::with_capacity(span[1] as usize);
        for &[range, weight, duration] in &self.paths[start..start + span[1] as usize] {
            let (a, n) = unpack(range);
            let mut row = Vec::with_capacity(n);
            for (i, &[non_critical, critical, expectation, actor]) in
                hits[a..a + n].iter().enumerate()
            {
                let (role, _) = unpack(actor);
                if ![non_critical, critical, expectation]
                    .iter()
                    .all(|n| n.is_finite())
                {
                    return Err(error("hits", format!("non-finite result at hit {}", a + i)));
                }
                let (at, target) = self.display[a + i];
                row.push(Hit {
                    at,
                    role,
                    target,
                    damage: Damage {
                        non_critical,
                        critical,
                        expectation,
                    },
                });
            }
            // Like the CPU scorer, accumulate equipment pulses after actor
            // events. Only reorder the display, preserving equal-time ties
            // (including participants of a single ranked reaction).
            row.sort_by_key(|hit| hit.at);
            output.push(Path {
                weight,
                duration,
                hits: row,
            });
        }
        Ok(output)
    }
}

impl Gpu {
    pub fn open(index: u32) -> Result<Self> {
        let device = Device::open(index)?;
        let contacts = device.compile("contact.hlsl", include_str!("../shaders/contact.hlsl"))?;
        let paths = device.compile("path.hlsl", include_str!("../shaders/path.hlsl"))?;
        let summaries = device.compile("summary.hlsl", include_str!("../shaders/summary.hlsl"))?;
        Ok(Self {
            device,
            contacts,
            paths,
            summaries,
        })
    }

    pub fn adapter(&self) -> &Adapter {
        &self.device.adapter
    }

    /// Resolve events in the native engine. Only numerical operands cross the
    /// GPU boundary. Each dispatch finishes before its input slots are reused.
    pub fn score(&mut self, request: &Request, detail: bool) -> Result<Batch> {
        self.score_with_control(
            request,
            detail,
            &SearchControl {
                cancelled: &AtomicBool::new(false),
                progress: &|_| {},
            },
        )
    }

    /// Cancellation is sampled at each probability branch. A dispatch that
    /// is already in flight completes. Never return a partly weighted row.
    pub fn score_with_control(
        &mut self,
        request: &Request,
        detail: bool,
        control: &SearchControl<'_>,
    ) -> Result<Batch> {
        let start = Instant::now();
        let mut batch = Batch::new(self.adapter().clone(), request.count());
        batch.report(control);
        let mut inputs = Inputs::default();
        let complete = request.visit(
            |row| {
                inputs.push(row, detail)?;
                if inputs.candidates.len() == BATCH_SIZE {
                    self.flush(&inputs, detail, &mut batch)?;
                    if batch.rows.len() < batch.candidates {
                        batch.report(control);
                    }
                    inputs = Inputs::default();
                }
                Ok(())
            },
            || control.cancelled.load(Ordering::Acquire),
        )?;
        if !inputs.candidates.is_empty() {
            self.flush(&inputs, detail, &mut batch)?;
        }
        batch.complete = complete;
        batch.cancelled = !complete;
        batch.stats.elapsed_us = start.elapsed().as_micros();
        batch.stats.peak_working_set_bytes = d3d::peak_working_set()?;
        batch.report(control);
        Ok(batch)
    }

    fn flush(&mut self, input: &Inputs, detail: bool, batch: &mut Batch) -> Result<()> {
        let start = Instant::now();
        let device = &mut self.device;
        let hits = device.writable::<PackedHit>((input.hits as usize).max(1))?;
        if !input.events.is_empty() {
            let terms = device.upload(&input.terms)?;
            let events = device.upload(&input.events)?;
            device.dispatch(
                &self.contacts,
                &[&terms, &events],
                &[&hits],
                input.events.len(),
            )?;
        }
        let paths = device.upload(&input.paths)?;
        let weighted = device.writable::<Weighted>(input.paths.len())?;
        device.dispatch(
            &self.paths,
            &[&hits, &paths],
            &[&weighted],
            input.paths.len(),
        )?;
        let rows = device.upload(&input.candidates)?;
        let result = device.writable::<PackedSummary>(input.ids.len())?;
        device.dispatch(
            &self.summaries,
            &[&weighted, &rows],
            &[&result],
            input.ids.len(),
        )?;
        let scores = device.read::<PackedSummary>(&result)?;
        let detail_hits = if detail && input.hits > 0 {
            device.read::<PackedHit>(&hits)?
        } else {
            Vec::new()
        };
        let stats = &mut batch.stats;
        stats.gpu_and_transfer_us += start.elapsed().as_micros();
        stats.dispatch_batches += 1;
        stats.paths += input.paths.len();
        stats.hits += input.hits as usize;
        stats.contacts += input.events.len();
        stats.terms += input.terms.len();
        stats.peak_buffer_bytes = stats.peak_buffer_bytes.max(input.storage_bytes(detail));
        for (i, a) in scores.into_iter().enumerate() {
            if !a.iter().all(|v| v.is_finite()) {
                return Err(error(
                    "summary",
                    format!("non-finite candidate {}", batch.rows.len()),
                ));
            }
            let span = input.candidates[i];
            batch.rows.push(Row {
                ids: input.ids[i],
                contributions: [a[0], a[1], a[2], a[3]],
                critical: [a[4], a[5], a[6], a[7]],
                non_critical: [a[8], a[9], a[10], a[11]],
                damage: a[12],
                dps: a[13],
                duration: a[14],
                probability_mass: a[15],
                branches: span[1] as usize,
                paths: if detail {
                    Some(input.details(span, &detail_hits)?)
                } else {
                    None
                },
            });
        }
        Ok(())
    }
}

impl JointScorer for Gpu {
    fn max_batch(&self) -> usize {
        BATCH_SIZE
    }

    fn score_batch(&mut self, rows: Vec<Candidate>) -> Result<Vec<Summary>> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = Inputs::default();
        let mut batch = Batch::new(self.adapter().clone(), rows.len());
        for row in rows {
            input.push(row, false)?;
        }
        self.flush(&input, false, &mut batch)?;
        Ok(batch
            .rows
            .into_iter()
            .map(|r| Summary {
                damage: r.damage,
                dps: r.dps,
                duration: r.duration,
                contributions: r.contributions,
                critical: r.critical,
                non_critical: r.non_critical,
                branches: r.branches,
                probability_mass: r.probability_mass,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuutar_core::{
        numeric::{Breakdown, Event, Path as Resolved},
        special::Modifiers,
        timeline::Time,
    };

    fn position(ms: u64, step: u32) -> Position {
        Position {
            time: Time::ms(ms),
            root: 0,
            order: 0,
            step,
        }
    }

    fn test_gpu() -> Gpu {
        let index = std::env::var("KUUTAR_GPU_ADAPTER")
            .unwrap()
            .parse()
            .unwrap();
        Gpu::open(index).unwrap()
    }

    fn sample() -> Candidate {
        let ordinary = Factors::Ordinary(Breakdown {
            scaling: 100.,
            multiplier: 1.25,
            fixed: 5.,
            bonus: 0.4,
            amplification: 1.5,
            defense: 0.5,
            resistance: 0.9,
            final_multiplier: 1.1,
            critical_rate: 0.3,
            critical_damage: 1.4,
        });
        let stats = Modifiers {
            base_bonus: 0.,
            reaction_bonus: 0.,
            mastery: 0.,
            multiplier: 1.,
            flat: 0.,
            elevation: 0.,
            critical_rate: 0.25,
            critical_damage: 1.,
        };
        let first = Factors::Special {
            base: 100.,
            coefficient: 1.,
            addend: 0.,
            stats,
            resistance: 0.,
        };
        let second = Factors::Special {
            base: 80.,
            coefficient: 1.,
            addend: 0.,
            stats: Modifiers {
                critical_rate: 0.5,
                ..stats
            },
            resistance: 0.,
        };
        let stellar = Factors::Special {
            base: 80.,
            coefficient: 1.6,
            addend: 32.,
            resistance: -0.4,
            stats: Modifiers {
                base_bonus: 0.15,
                reaction_bonus: 0.25,
                mastery: 500.,
                multiplier: 1.35,
                flat: 75.,
                elevation: 0.1,
                critical_rate: 1.25,
                critical_damage: 0.2,
            },
        };
        let one = Resolved {
            weight: 0.25,
            duration: 10.,
            events: vec![
                Event {
                    at: position(100, 0),
                    target: 0,
                    offset: 0,
                    members: 1,
                    shots: 0,
                },
                Event {
                    at: position(100, 1),
                    target: 1,
                    offset: 1,
                    members: 1,
                    shots: 0,
                },
            ],
            terms: vec![
                Term {
                    role: 0,
                    weight: 1.,
                    factors: ordinary,
                },
                Term {
                    role: 3,
                    weight: 1.,
                    factors: stellar,
                },
            ],
        };
        let two = Resolved {
            weight: 0.75,
            duration: 20.,
            events: vec![Event {
                at: position(200, 0),
                target: 0,
                offset: 0,
                members: 2,
                shots: 1,
            }],
            terms: vec![
                Term {
                    role: 1,
                    weight: 1.33,
                    factors: first,
                },
                Term {
                    role: 2,
                    weight: 1.33,
                    factors: second,
                },
            ],
        };
        Candidate {
            ids: std::array::from_fn(|i| std::array::from_fn(|j| (i * 5 + j + 1) as u64)),
            paths: vec![one, two],
        }
    }

    #[test]
    fn display_interleaves_delayed_hits_without_reordering_equal_positions() {
        // The last two contributions were collected after the main timeline.
        // They belong earlier in the display. Never sort ties by actor ID.
        let at = position(8500, 0);
        let data = Inputs {
            paths: vec![[pair(0, 5), 1., 10.]],
            display: vec![
                (position(7000, 0), 0),
                (position(8500, 1), 1),
                (position(9100, 0), 2),
                (at, 3),
                (at, 4),
            ],
            ..Default::default()
        };
        let packed = [0, 1, 1, 3, 2].map(|role| [10., 20., 15., pair(role, 0)]);
        let paths = data.details([0, 1], &packed).unwrap();
        let order: Vec<_> = paths[0].hits.iter().map(|h| (h.role, h.target)).collect();
        assert_eq!(order, [(0, 0), (3, 3), (2, 4), (1, 1), (1, 2)]);
    }

    #[test]
    fn buffer_indices_cover_both_weighted_paths_without_splitting_a_ranked_event() {
        let mut data = Inputs::default();
        data.push(sample(), true).unwrap();
        data.push(sample(), true).unwrap();
        assert_eq!(data.candidates, [[0, 2], [2, 2]]);
        assert_eq!(data.events[5], [6, 2, 1, 6]);
        assert_eq!(unpack(data.paths[3][0]), (6, 2));
        let targets: Vec<_> = data.display.iter().map(|&(_, target)| target).collect();
        assert_eq!(targets, [0, 1, 0, 0, 0, 1, 0, 0]);
        assert_eq!(data.hits, 8);
        assert_eq!(unpack(data.terms[3][13]), (2, 1));
    }

    #[test]
    #[ignore = "requires a hardware D3D11 adapter selected by KUUTAR_GPU_ADAPTER"]
    fn hardware_resolves_full_factors_independent_crit_rolls_and_weighted_duration() {
        let mut gpu = test_gpu();
        let mut batch = Batch::new(gpu.adapter().clone(), 65);
        let mut data = Inputs::default();
        for _ in 0..65 {
            data.push(sample(), true).unwrap();
        }
        gpu.flush(&data, true, &mut batch).unwrap();
        let close = |x: f64, y: f64| assert!((x - y).abs() < 1e-10, "{x} vs {y}");
        for row in &batch.rows {
            let paths = row.paths.as_ref().unwrap();
            let ordinary = (100. * 1.25 + 5.) * 1.4 * 1.5 * 0.5 * 0.9 * 1.1;
            let stellar = ((80. * 1.6 + 32.) * 1.15 * (1. + 0.25 + 1.2) * 1.35 + 75.) * 1.1 * 1.2;
            close(paths[0].hits[0].damage.non_critical, ordinary);
            close(paths[0].hits[1].damage.expectation, stellar * 1.2);
            // Rolls 00, 10, 01 and 11 have masses .375, .125, .375, .125.
            // Only 01 reverses the order. Mean shares are 63.75 and 54.
            close(paths[1].hits[0].damage.expectation, 63.75 * 1.33);
            close(paths[1].hits[1].damage.expectation, 54. * 1.33);
            close(row.critical[1], 0.75 * 120. * 1.33);
            close(row.non_critical[2], 0.75 * 24. * 1.33);
            let total = 0.25 * (ordinary * 1.42 + stellar * 1.2) + 0.75 * (63.75 + 54.) * 1.33;
            close(row.damage, total);
            close(row.duration, 17.5);
            close(row.dps, total / 17.5);
        }
        assert_eq!(batch.rows.len(), 65);
    }

    #[test]
    #[ignore = "requires a hardware D3D11 adapter selected by KUUTAR_GPU_ADAPTER"]
    fn cancellation_preserves_dispatched_candidates_and_allows_a_new_score() {
        let mut gpu = test_gpu();
        let input: serde_json::Value = serde_json::from_str(include_str!(
            "../../docs/specs/native-rust-kernel/baseline/team-lunar-input.json"
        ))
        .unwrap();
        let team = &input["team"];
        let inventory: Vec<_> = team["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|p| p["artifacts"].as_array().unwrap())
            .collect();
        let ids: Ids =
            std::array::from_fn(|r| std::array::from_fn(|s| 100 * r as u64 + s as u64 + 1));
        let request: Request = serde_json::from_value(serde_json::json!({
            "team":team,"inventory":inventory,"candidates":vec![ids;BATCH_SIZE+1],
        }))
        .unwrap();
        let stop = AtomicBool::new(false);
        let progress = |p: SearchProgress| {
            if p.evaluated == BATCH_SIZE {
                stop.store(true, Ordering::Release);
            }
        };
        let control = SearchControl {
            cancelled: &stop,
            progress: &progress,
        };
        let partial = gpu.score_with_control(&request, false, &control).unwrap();
        assert!(!partial.complete && partial.cancelled);
        assert_eq!(partial.rows.len(), BATCH_SIZE);
        let done = gpu.score(&request, true).unwrap();
        assert!(done.complete && !done.cancelled);
        assert_eq!(done.rows.len(), request.count());
        assert_eq!(done.rows[0].damage, partial.rows[0].damage);
        assert_eq!(done.stats.dispatch_batches, 2);
        assert_eq!(done.rows[0].paths.as_ref().unwrap()[0].hits.len(), 102);
    }
}
