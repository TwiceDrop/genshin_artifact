use super::{SpecialEvent, SpecialKind};
use crate::timeline::{Position, Time};
use serde::{Deserialize, Serialize};

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MityaConfig {
    pub role: usize,
    pub constellation: u8,
    pub talent1: bool,
    pub talent4: bool,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
pub enum CoreMode {
    Steady,
    Overload,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
pub enum BeaconGrant {
    Generation,
    Skill,
    Burst,
    Refund,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
pub struct MityaState {
    pub mode: Option<CoreMode>,
    pub beacons: u8,
    pub crit_stacks: u8,
}

struct Generation {
    source: String,
    next: Position,
    until: Time,
}

/// The beacon clock belongs to Mitya. Generating and refreshing it never
/// involves another Electro application or another reaction.
pub(super) struct Mitya {
    config: MityaConfig,
    mode: Option<(CoreMode, Time)>,
    beacons: u8,
    beacon_until: Time,
    crit_stacks: u8,
    crit_until: Time,
    generation: Option<Generation>,
}

const INTERVAL: Time = Time::ms(1500);

impl Mitya {
    pub fn new(config: MityaConfig) -> Self {
        Self {
            config,
            mode: None,
            beacons: 0,
            beacon_until: Time::ms(0),
            crit_stacks: 0,
            crit_until: Time::ms(0),
            generation: None,
        }
    }

    pub fn set_core(&mut self, mode: CoreMode, until: Time) {
        self.mode = Some((mode, until));
    }

    pub fn state(&self, time: Time) -> MityaState {
        MityaState {
            mode: self
                .mode
                .filter(|(_, until)| time < *until)
                .map(|(mode, _)| mode),
            beacons: if time < self.beacon_until {
                self.beacons
            } else {
                0
            },
            crit_stacks: if time < self.crit_until {
                self.crit_stacks
            } else {
                0
            },
        }
    }

    pub fn spend(&mut self, time: Time, n: u8) -> u8 {
        let live = self.state(time).beacons;
        let spent = live.min(n);
        self.beacons = live - spent;
        spent
    }

    pub fn lifetime(&self) -> Time {
        Time::ms(if self.config.talent4 { 10000 } else { 6000 })
    }

    pub fn start(&mut self, fact: &SpecialEvent) {
        let now = fact.at.time;
        let extended = self.config.talent1 && self.state(now).mode == Some(CoreMode::Overload);
        let until = now + Time::ms(if extended { 6000 } else { 3000 });
        if let Some(active) = &mut self.generation {
            if now <= active.until {
                active.until = until;
                return;
            }
        }
        self.generation = Some(Generation {
            source: fact.id.clone(),
            until,
            next: Position {
                time: now + INTERVAL,
                root: fact.at.root + 10,
                order: fact.at.order,
                step: 0,
            },
        });
    }

    pub fn next(&self) -> Option<Position> {
        let cycle = self.generation.as_ref()?;
        (cycle.next.time <= cycle.until).then_some(cycle.next)
    }

    pub fn tick(&mut self) -> SpecialEvent {
        let cycle = self
            .generation
            .as_mut()
            .expect("a scheduled beacon has a cause");
        let at = cycle.next;
        cycle.next = Position {
            time: at.time + INTERVAL,
            root: at.root + 10,
            ..at
        };
        let source = cycle.source.clone();
        self.gain(&source, at, BeaconGrant::Generation)
    }

    pub fn gain(&mut self, parent: &str, at: Position, source: BeaconGrant) -> SpecialEvent {
        let amount = match source {
            BeaconGrant::Burst => 3,
            BeaconGrant::Generation | BeaconGrant::Skill | BeaconGrant::Refund => 1,
        };
        let state = self.state(at.time);
        let limit = if self.config.constellation >= 1 { 5 } else { 4 };
        let total = state.beacons + amount;
        let overflow = if state.mode == Some(CoreMode::Steady) {
            total.saturating_sub(limit)
        } else {
            0
        };
        self.beacons = total.min(limit);
        self.beacon_until = at.time + self.lifetime();
        if self.config.talent4 {
            self.crit_stacks = (state.crit_stacks + amount).min(4);
            self.crit_until = at.time + Time::ms(15000);
        }
        SpecialEvent {
            id: format!("{parent}/beacon/{}", at.time.ticks()),
            parent: parent.into(),
            at,
            role: self.config.role,
            targets: Vec::new(),
            kind: SpecialKind::BeaconGained {
                source,
                before: state.beacons,
                after: self.beacons,
                crit_stacks: self.crit_stacks,
                overflow,
            },
        }
    }
}
