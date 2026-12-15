use super::{position, Impact, ImpactKind, SpecialEvent, SpecialKind};
use crate::timeline::{Contact, Element, Outcome, Position, Target, Time};

#[derive(Clone, Default)]
struct Ice {
    amount: f64,
    decay: f64,
    frozen: f64,
}

struct Vortex {
    born_from: String,
    expires: Position,
    trigger: SpecialEvent,
    contributors: Vec<bool>,
    stacks: u8,
    wandering: bool,
}

/// Ice belongs to specific targets and appliers. The vortex is shared by the
/// encounter, with the most recent trigger as its owner.
pub(super) struct Wind {
    sources: Vec<Vec<Ice>>,
    vortex: Option<Vortex>,
    enhanced_ready: Time,
    support_until: Time,
    lingering_until: Time,
    pub shred_until: Time,
    pub radiant_until: Time,
    pub coefficient: f64,
}

impl Wind {
    pub fn new(actors: usize, targets: usize, enhanced: bool) -> Self {
        Self {
            sources: vec![vec![Ice::default(); actors]; targets],
            vortex: None,
            enhanced_ready: Time::ms(0),
            support_until: Time::ms(0),
            lingering_until: Time::ms(0),
            shred_until: Time::ms(0),
            radiant_until: Time::ms(0),
            coefficient: if enhanced { 1.1 } else { 1.0 },
        }
    }

    pub fn advance(&mut self, elapsed: f64, targets: &[Target]) {
        for (actors, target) in self.sources.iter_mut().zip(targets) {
            for ice in actors {
                ice.amount = (ice.amount - elapsed * ice.decay).clamp(0.0, target.cryo.amount);
                ice.frozen = ice.frozen.min(target.frozen.amount);
            }
        }
    }

    pub fn record(&mut self, e: &Contact, outcome: Outcome, target: &Target, actor: Element) {
        let ice = &mut self.sources[e.target][e.role];
        if outcome.attached {
            let amount = 0.8 * e.gauge;
            if ice.amount == 0.0 {
                ice.decay = amount / (7.0 + 2.5 * e.gauge);
            }
            ice.amount = ice.amount.max(amount);
        }
        if actor == Element::Cryo && target.frozen.amount > 0.0 {
            ice.frozen = target.frozen.amount;
        }
    }

    pub fn support(&mut self, now: Time, duration: Time) {
        self.support_until = now + duration;
        if let Some(vortex) = &mut self.vortex {
            vortex.wandering = true;
            self.shred_until = now + Time::ms(6000);
        }
    }

    pub fn wandering(&self, now: Time) -> bool {
        now < self.lingering_until || self.vortex.as_ref().is_some_and(|v| v.wandering)
    }

    pub fn count(&self) -> u8 {
        self.vortex.as_ref().map_or(0, |v| v.stacks)
    }

    pub fn next(&self) -> Option<Position> {
        self.vortex.as_ref().map(|v| v.expires)
    }

    pub fn react(
        &mut self,
        e: &Contact,
        target: &mut Target,
        enhanced: bool,
    ) -> (SpecialEvent, SpecialEvent) {
        let aura = if target.frozen.amount > 0.0 {
            &mut target.frozen.amount
        } else {
            &mut target.cryo.amount
        };
        *aura = (*aura - 0.5 * e.gauge).max(0.0);
        let members: Vec<_> = self.sources[e.target]
            .iter()
            .enumerate()
            .filter_map(|(role, ice)| {
                (role == e.role || ice.amount > 0.0 || ice.frozen > 0.0).then_some(role)
            })
            .collect();
        let now = e.at.time;
        let supported = now < self.support_until;
        let create = self.vortex.as_ref().is_none_or(|v| now >= v.expires.time);
        let stacks = if create {
            if supported {
                self.shred_until = now + Time::ms(6000);
            }
            if enhanced && now >= self.enhanced_ready {
                self.enhanced_ready = now + Time::ms(1000);
                2
            } else {
                1
            }
        } else {
            let vortex = self.vortex.as_ref().unwrap();
            vortex.stacks + u8::from(vortex.born_from != e.id)
        };
        let fact = SpecialEvent::contact(
            e,
            "stellar-swirl",
            9,
            SpecialKind::StellarSwirl {
                contributors: members.clone(),
                stacks,
            },
        );
        if create {
            self.vortex = Some(Vortex {
                born_from: e.id.clone(),
                expires: position(now + Time::frames(181), e.at.root),
                trigger: fact.clone(),
                contributors: vec![false; self.sources[e.target].len()],
                stacks,
                wandering: supported,
            });
        }
        let vortex = self.vortex.as_mut().unwrap();
        vortex.stacks = stacks;
        vortex.trigger = fact.clone();
        for &role in &members {
            vortex.contributors[role] = true;
        }
        self.radiant_until = now + Time::ms(if supported { 12000 } else { 8000 });
        let mut hit = fact.child(
            "wind",
            Position {
                time: now + Time::frames(3),
                ..fact.after()
            },
            SpecialKind::Hit(Impact {
                kind: ImpactKind::Wind,
                snapshot: fact.at,
                contributors: members,
                coefficient: 0.75 * self.coefficient,
                domain_double: false,
                catalog: None,
            }),
        );
        hit.targets = (0..self.sources.len()).collect();
        (fact, hit)
    }

    pub fn burst(&mut self, at: Position) -> [SpecialEvent; 2] {
        let vortex = self.vortex.take().expect("only an active vortex can burst");
        if vortex.wandering {
            self.lingering_until = at.time + Time::ms(5000);
            self.shred_until = at.time + Time::ms(6000);
        }
        let contributors = vortex
            .contributors
            .into_iter()
            .enumerate()
            .filter_map(|(role, active)| active.then_some(role))
            .collect();
        let mut burst = vortex.trigger.child(
            "burst",
            at,
            SpecialKind::VortexBurst {
                stacks: vortex.stacks,
            },
        );
        burst.targets = (0..self.sources.len()).collect();
        let hit = burst.child(
            "ice",
            burst.after(),
            SpecialKind::Hit(Impact {
                kind: ImpactKind::Vortex,
                snapshot: at,
                contributors,
                coefficient: self.coefficient * if vortex.stacks >= 3 { 3.0 } else { 2.0 },
                domain_double: false,
                catalog: None,
            }),
        );
        [burst, hit]
    }
}
