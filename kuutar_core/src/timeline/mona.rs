use super::{Application, Icd, Time};
use serde::{Deserialize, Serialize};

pub(super) const ARM: Time = Time::frames(107);
pub(super) const LIMIT: Time = Time::ms(8000);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BubbleTiming {
    Automatic,
    Delay(Time),
}

impl BubbleTiming {
    pub(super) fn delay(self) -> Time {
        match self {
            Self::Automatic => LIMIT,
            Self::Delay(time) => time,
        }
    }
}

/// The initial, non-damaging application and the later hit share one clock.
pub(super) fn application(gauge: f64) -> Application {
    Application {
        gauge,
        icd: Some(Icd {
            group: "mona.burst".into(),
            hits: 3,
            interval: Time::ms(2500),
        }),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum BubbleTrigger {
    Timer,
    Thaw,
    Impulse,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Omen {
    pub target: usize,
    pub source: String,
    pub start: Time,
    pub end: Time,
    pub bonus: f64,
}

#[derive(Clone, Copy)]
struct Bubble {
    cast: usize,
    automatic: bool,
    duration: Time,
}

#[derive(Clone, Copy, Default)]
struct State {
    window: Option<usize>,
    bubble: Option<Bubble>,
}

pub(super) struct Mona {
    targets: Vec<State>,
    pub windows: Vec<Omen>,
}

impl Mona {
    pub fn new(count: usize) -> Self {
        Self {
            targets: vec![State::default(); count],
            windows: Vec::new(),
        }
    }

    pub fn arm(
        &mut self,
        cast: usize,
        source: &str,
        targets: &[usize],
        now: Time,
        talent: u8,
        timing: BubbleTiming,
    ) {
        let duration = Time::ms(match talent {
            1..=3 => 4000,
            4..=6 => 4500,
            _ => 5000,
        });
        let bonus = f64::from(40 + 2 * talent.min(10)) / 100.0;
        for &target in targets {
            let state = &mut self.targets[target];
            if let (Some(index), Some(_)) = (state.window, state.bubble) {
                self.windows[index].end = now;
            }
            state.bubble = Some(Bubble {
                cast,
                automatic: timing == BubbleTiming::Automatic,
                duration,
            });
            state.window = Some(self.windows.len());
            self.windows.push(Omen {
                target,
                source: source.to_owned(),
                start: now,
                end: now + timing.delay() + duration,
                bonus,
            });
        }
    }

    pub fn bonus(&self, target: usize, now: Time) -> f64 {
        self.targets[target]
            .window
            .map(|index| &self.windows[index])
            .filter(|window| now < window.end)
            .map_or(0.0, |window| window.bonus)
    }

    /// A deadline is scoped to its original cast. A replaced bubble therefore
    /// cannot fire a second time or shorten the current Omen.
    pub fn pop(&mut self, target: usize, now: Time, deadline: Option<usize>) -> Option<usize> {
        let state = &mut self.targets[target];
        let bubble = state.bubble?;
        if !deadline.map_or(bubble.automatic, |cast| bubble.cast == cast) {
            return None;
        }
        state.bubble = None;
        self.windows[state.window?].end = now + bubble.duration;
        Some(bubble.cast)
    }
}
