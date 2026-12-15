use super::{Element, Position, Time};
use serde::{Deserialize, Serialize};

/// One target of an actual elemental application that passed its ICD.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub id: String,
    pub at: Position,
    pub role: usize,
    pub target: usize,
    pub element: Element,
    pub gauge: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub attached: bool,
    pub froze: bool,
    pub conducted: bool,
}

/// Ordinary element, with loss in units per second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Aura {
    pub amount: f64,
    pub decay: f64,
}

impl Aura {
    fn advance(&mut self, elapsed: f64) {
        self.amount -= elapsed * self.decay;
        if self.amount < 1e-12 {
            self.amount = 0.0;
        }
    }

    fn attach(&mut self, units: f64, cap: f64) {
        let taxed = 0.8 * units;
        if self.amount == 0.0 {
            self.decay = taxed / (7.0 + 2.5 * units);
        }
        self.amount = self.amount.max(taxed.min(cap));
    }

    fn spend(&mut self, units: f64) -> f64 {
        let spent = self.amount.min(units);
        self.amount -= spent;
        spent
    }
}

/// Frozen has its own gauge and its own accelerating loss in units per frame.
/// Reapplying it changes the amount only. The rate recovers after depletion.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Frozen {
    pub amount: f64,
    pub decay: f64,
}

impl Default for Frozen {
    fn default() -> Self {
        Self {
            amount: 0.0,
            decay: Self::MIN,
        }
    }
}

impl Frozen {
    const MIN: f64 = 1.0 / 150.0;
    const ACCEL: f64 = 1.0 / 36000.0;

    fn loss(&self, frames: u64) -> f64 {
        let n = frames as f64;
        n * (self.decay + (n + 1.0) * Self::ACCEL / 2.0)
    }

    /// First whole frame on which this gauge will be exhausted.
    pub fn thaw_in(&self, limit: u64) -> Option<u64> {
        if self.amount == 0.0 || self.loss(limit) < self.amount {
            return None;
        }
        let (mut lo, mut hi) = (1, limit);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.loss(mid) >= self.amount {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Some(lo)
    }

    pub fn advance(&mut self, frames: u64) {
        let active = if self.amount == 0.0 {
            0
        } else {
            self.thaw_in(frames).unwrap_or(frames)
        };
        self.amount = (self.amount - self.loss(active)).max(0.0);
        let recovery = 2.0 * (frames - active) as f64;
        self.decay = Self::MIN.max(self.decay + (active as f64 - recovery) * Self::ACCEL);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Target {
    pub hydro: Aura,
    pub cryo: Aura,
    pub electro: Aura,
    pub frozen: Frozen,
}

impl Target {
    pub fn advance(&mut self, from: Time, to: Time) {
        let elapsed = (to - from).seconds();
        self.hydro.advance(elapsed);
        self.cryo.advance(elapsed);
        self.electro.advance(elapsed);
        self.frozen.advance(to.frame() - from.frame());
    }

    pub fn cryo_affected(&self) -> bool {
        self.frozen.amount > 0.0 || self.cryo.amount > 0.0
    }

    pub fn blizzard_crit(&self) -> f64 {
        if self.frozen.amount > 0. {
            0.4
        } else if self.cryo_affected() {
            0.2
        } else {
            0.
        }
    }

    /// Consumes the old element only. Remaining trigger gauge never becomes a
    /// second aura on the same contact. Ordinary reactions are explicit choices.
    pub fn apply(&mut self, contact: &Contact, can_freeze: bool, stellar_conduct: bool) -> Outcome {
        use Element::*;
        let mut out = Outcome::default();
        let mut left = contact.gauge;
        if stellar_conduct {
            match contact.element {
                Cryo if self.frozen.amount == 0.0 => {
                    let spent = self.electro.spend(left);
                    out.conducted = spent > 0.0;
                    left -= spent;
                }
                Electro if self.cryo_affected() => {
                    left -= self.cryo.spend(left);
                    self.frozen.amount = (self.frozen.amount - left).max(0.0);
                    out.conducted = true;
                }
                _ => {}
            }
        }
        let spent = match contact.element {
            Hydro => self.cryo.spend(left),
            Cryo => self.hydro.spend(left),
            _ => 0.0,
        };
        out.froze = spent > 0.0;
        if out.froze && can_freeze {
            self.frozen.amount = self.frozen.amount.max(2.0 * spent);
        }
        if !out.froze && !out.conducted {
            match contact.element {
                Hydro => self.hydro.attach(left, left),
                Cryo => self.cryo.attach(left, left),
                Electro => {
                    let cap = if self.frozen.amount == 0.0 && self.hydro.amount > 0.0 {
                        self.hydro.amount
                    } else {
                        left
                    };
                    self.electro.attach(left, cap);
                }
                _ => return out,
            }
            out.attached = true;
        }
        out
    }
}
