//! Track a probability mass at each Royal weapon stack count. A critical
//! heal may reveal information about the count without spending any stack.
use super::Rules;
use crate::{
    equipment::weapons::royal_rate,
    panel::{Panel, Stat::*},
    rotation::Segment,
};

#[derive(Clone, Copy)]
pub(crate) struct Royal {
    mass: [f64; 6],
    step: f64,
    per_hit: bool,
    extension: bool,
}

impl Rules {
    pub(crate) fn royal(&self, role: usize) -> Option<Royal> {
        let w = &self.weapons[role];
        let per_hit = match w.weapon.name.as_str() {
            "RoyalLongsword" | "RoyalSpear" | "RoyalGrimoire" => true,
            "RoyalGreatsword" | "RoyalBow" => false,
            _ => return None,
        };
        Some(Royal {
            mass: [1., 0., 0., 0., 0., 0.],
            step: 0.06 + 0.02 * w.weapon.refine as f64,
            per_hit,
            extension: crate::catalog::uses_extension(&w.owner),
        })
    }
}

impl Royal {
    fn lanes(&self, base: f64) -> [f64; 6] {
        std::array::from_fn(|i| (base + self.step * i as f64).clamp(0., 1.))
    }

    pub(crate) fn probability(&self, base: f64) -> f64 {
        // The sum can round one ulp below one. Normalize by that same
        // sum so a guaranteed heal never creates an impossible miss.
        let positive = self
            .mass
            .iter()
            .zip(self.lanes(base))
            .map(|(mass, rate)| mass * rate)
            .sum::<f64>();
        positive / self.mass.iter().sum::<f64>()
    }

    /// Bayes update on a healing roll. The next hit sees the conditional
    /// distribution, so repeated healing decisions need no new hit rolls.
    pub(crate) fn observe_heal(&mut self, base: f64, success: bool) {
        let mut total = 0.;
        let lanes = self.lanes(base);
        for (mass, rate) in self.mass.iter_mut().zip(lanes) {
            *mass *= if success { rate } else { 1. - rate };
            total += *mass;
        }
        for value in &mut self.mass {
            *value /= total;
        }
    }

    fn advance(&mut self, base: f64) -> f64 {
        let mut next = [0.; 6];
        for (i, (mass, rate)) in self.mass.into_iter().zip(self.lanes(base)).enumerate() {
            next[0] += mass * rate;
            next[(i + 1).min(5)] += mass * (1. - rate);
        }
        self.mass = next;
        next[0] - base.clamp(0., 1.)
    }

    fn steady(&self, p: &Panel) -> f64 {
        let rate = p[CriticalRate];
        royal_rate(rate, self.step) - rate.clamp(0., 1.)
    }

    pub(crate) fn shared_bonus(&self, p: &Panel) -> f64 {
        if self.extension {
            self.steady(p)
        } else {
            0.
        }
    }

    pub(crate) fn contact(&mut self, p: &Panel, s: &Segment) -> f64 {
        // The published bow and claymore use the stationary rate only on
        // ordinary skills. Shared reaction pools never consume a stack.
        if !self.per_hit {
            return if s.model.is_none() {
                self.steady(p)
            } else {
                0.
            };
        }
        let (bonus, additional) = match s.model.as_deref() {
            Some("direct.lunarCrystallize") => (p[CriticalMoonReaction], 0.),
            Some("direct.stellarSwirl" | "reaction.stellarSwirl") => {
                (p[StellarSwirlCritRate], self.shared_bonus(p))
            }
            Some("direct.stellarConduct" | "reaction.stellarConduct") => {
                (p[StellarConductCritRate], self.shared_bonus(p))
            }
            _ => {
                let rate = match s.category.as_str() {
                    "normal" => p[CriticalNormalAttack],
                    "charged" => p[CriticalChargedAttack],
                    "plunge" => p[CriticalPlungingAttack],
                    "skill" => p[CriticalElementalSkill],
                    "burst" => p[CriticalElementalBurst],
                    _ => 0.,
                };
                (rate, 0.)
            }
        };
        let base = p.attack_crit(s.element).0 + bonus + additional;
        additional + self.advance(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn initial() -> Royal {
        Royal {
            mass: [1., 0., 0., 0., 0., 0.],
            step: 0.08,
            per_hit: true,
            extension: false,
        }
    }

    #[test]
    fn successive_hits_reset_or_gain_one_stack() {
        let mut counter = initial();
        for expected in [0.20, 0.264, 0.30496] {
            assert!((0.2 + counter.advance(0.20) - expected).abs() < 1e-12);
        }
    }

    #[test]
    fn full_critical_rate_has_no_zero_mass_failure_branch() {
        let mut counter = initial();
        counter.mass = [0.7, 0.1, 0.1, 0.1, 0., 0.];
        assert_eq!(counter.probability(1.), 1.);
        counter.observe_heal(1., true);
        assert_eq!(counter.probability(1.), 1.);
    }

    #[test]
    fn healing_observation_conditions_the_next_roll_without_consuming_stacks() {
        let mut counter = initial();
        counter.advance(0.2);
        // After one hit 20% have zero stacks and 80% have one. Given a
        // critical heal, those two masses are now 4/26.4 and 22.4/26.4.
        let p = counter.probability(0.2);
        assert!((p - 0.264).abs() < 1e-12);
        let mut success = counter;
        success.observe_heal(0.2, true);
        counter.observe_heal(0.2, false);
        let yes = success.probability(0.2);
        let no = counter.probability(0.2);
        assert!((yes - (0.04 * 0.2 + 0.224 * 0.28) / 0.264).abs() < 1e-12);
        assert!((no - (0.16 * 0.2 + 0.576 * 0.28) / 0.736).abs() < 1e-12);
        assert!((p * yes + (1. - p) * no - p).abs() < 1e-12);
    }
}
