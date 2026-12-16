use serde::{Deserialize, Serialize};
use std::ops::{Add, Sub};

/// Exact action time. One tick is 1/3000 s, the common subdivision of a
/// millisecond and a 60 Hz frame. Only the frozen gauge samples whole frames.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Time(u64);

impl Time {
    pub const fn from_ticks(ticks: u64) -> Self {
        Self(ticks)
    }

    pub const fn ms(value: u64) -> Self {
        Self(value * 3)
    }

    pub const fn frames(value: u64) -> Self {
        Self(value * 50)
    }

    pub const fn frame(self) -> u64 {
        self.0 / 50
    }

    pub const fn ticks(self) -> u64 {
        self.0
    }

    pub fn seconds(self) -> f64 {
        self.0 as f64 / 3000.0
    }
}

impl Add for Time {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl Sub for Time {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}

/// Root commands resolve in axis order. Within a root, each contact owns its
/// causal steps. An expiry at the same instant precedes all root commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub time: Time,
    pub root: i32,
    pub order: i32,
    pub step: u32,
}
