use super::{SpecialEvent, SpecialKind};
use crate::timeline::Time;
use serde::{Deserialize, Serialize};

/// Finite catalogue stacks exist from C1. C6 changes the grant and cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinneaConfig {
    pub role: usize,
    pub constellation: u8,
}

/// One possible shot. The weights of primary shots sum to 1. An additional
/// shot uses the remaining catalogue and adds its own probability mass.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shot {
    pub weight: f64,
    /// Indexed by actual party slot, prior to ranking.
    pub defense_ratio: [f64; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CatalogProjection {
    pub owner: usize,
    pub shots: Vec<Shot>,
}

/// The next launch depends only on the number of unused stacks. Keep its
/// 19 possible values separate instead of spending an average number.
pub(super) struct Catalog {
    owner: usize,
    unit: usize,
    scale: f64,
    expires: Time,
    distribution: [f64; 19],
}

impl Catalog {
    pub fn new(config: LinneaConfig) -> Self {
        let six = config.constellation == 6;
        let mut distribution = [0.0; 19];
        distribution[0] = 1.0;
        Self {
            owner: config.role,
            unit: if six { 2 } else { 1 },
            scale: if six { 1.5 } else { 1.0 },
            expires: Time::ms(0),
            distribution,
        }
    }

    fn expire(&mut self, now: Time) {
        if now >= self.expires {
            self.distribution = [0.0; 19];
            self.distribution[0] = 1.0;
        }
    }

    pub fn remaining(&self, now: Time) -> f64 {
        if now >= self.expires {
            return 0.0;
        }
        self.distribution
            .iter()
            .enumerate()
            .map(|(n, &p)| n as f64 * p)
            .sum()
    }

    fn changed(&self, cause: &SpecialEvent, previous: f64) -> SpecialEvent {
        let mut event = cause.child(
            "catalog",
            cause.after(),
            SpecialKind::CatalogChanged {
                previous,
                remaining: self.remaining(cause.at.time),
            },
        );
        event.role = self.owner;
        event
    }

    pub fn grant_harmony(&mut self, cause: &SpecialEvent) -> SpecialEvent {
        let previous = self.remaining(cause.at.time);
        self.grant(cause.at.time, if self.unit == 2 { 18 } else { 6 });
        self.changed(cause, previous)
    }

    pub fn grant(&mut self, now: Time, amount: usize) {
        self.expire(now);
        let mut next = [0.0; 19];
        for (n, &p) in self.distribution.iter().enumerate() {
            next[(n + amount).min(18)] += p;
        }
        self.distribution = next;
        self.expires = now + Time::ms(10000);
    }

    /// Unlike a ranked reaction, the flat bonus of a single direct hit is
    /// linear. Return its mean DEF ratio while retaining the full next state.
    pub fn direct(&mut self, now: Time, mega: bool) -> f64 {
        self.expire(now);
        let limit = self.unit * if mega { 5 } else { 1 };
        let mut next = [0.0; 19];
        let mut mean = 0.0;
        for (n, &p) in self.distribution.iter().enumerate() {
            let used = n.min(limit);
            mean += used as f64 * p;
            next[n - used] += p;
        }
        self.distribution = next;
        mean * self.scale * if mega { 1.5 } else { 0.75 }
    }

    pub fn launch(
        &mut self,
        cause: &SpecialEvent,
        contributors: &[usize],
        double: bool,
    ) -> (CatalogProjection, SpecialEvent) {
        let now = cause.at.time;
        self.expire(now);
        let before = self.remaining(now);
        let mut next = [0.0; 19];
        let mut shots = Vec::new();
        for (n, &p) in self
            .distribution
            .iter()
            .enumerate()
            .filter(|(_, p)| **p > 0.0)
        {
            let mut remaining = n;
            let mut shoot = |remaining: &mut usize, weight: f64| {
                let mut defense_ratio = [0.0; 4];
                for &role in contributors {
                    let spend = self.unit.min(*remaining);
                    *remaining -= spend;
                    defense_ratio[role] = 0.75 * self.scale * spend as f64;
                }
                shots.push(Shot {
                    weight,
                    defense_ratio,
                });
            };
            shoot(&mut remaining, p);
            if double {
                next[remaining] += p * 0.67;
                shoot(&mut remaining, p * 0.33);
                next[remaining] += p * 0.33;
            } else {
                next[remaining] += p;
            }
        }
        self.distribution = next;
        (
            CatalogProjection {
                owner: self.owner,
                shots,
            },
            self.changed(cause, before),
        )
    }
}
