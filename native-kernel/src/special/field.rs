use super::{conduct_coefficient, position, SpecialEvent, SpecialKind};
use crate::timeline::{Contact, Position, Time};

/// The prism lifetime and its last four-second reward expire independently.
/// A refresh only extends the former. There is one record clock per actor.
pub(super) struct Polestar {
    window: Option<Window>,
    ready: Vec<Time>,
    reward_until: Time,
    count: u8,
}

struct Window {
    cause: SpecialEvent,
    expires: Time,
    settle: Time,
    pending: u8,
}

impl Polestar {
    pub fn new(actors: usize) -> Self {
        Self {
            window: None,
            ready: vec![Time::ms(0); actors],
            reward_until: Time::ms(0),
            count: 0,
        }
    }

    pub fn active(&self) -> bool {
        self.window.is_some()
    }

    pub fn reward(&self, time: Time) -> Option<u8> {
        (time < self.reward_until).then_some(self.count)
    }

    pub fn pending(&self) -> u8 {
        self.window.as_ref().map_or(0, |window| window.pending)
    }

    pub fn next(&self) -> Option<Position> {
        let window = self.window.as_ref()?;
        Some(position(window.expires.min(window.settle), i32::MIN))
    }

    pub fn advance(&mut self, at: Position, enhanced: bool) -> SpecialEvent {
        let window = self.window.as_mut().expect("only a live field has a timer");
        if at.time == window.expires {
            let event = window.cause.child("expire", at, SpecialKind::FieldExpired);
            self.window = None;
            return event;
        }
        self.count = std::mem::take(&mut window.pending);
        window.settle = at.time + Time::ms(4000);
        self.reward_until = window.settle;
        let kind = SpecialKind::FieldSettled {
            count: self.count,
            coefficient: conduct_coefficient(self.count, enhanced),
        };
        window
            .cause
            .child(&format!("settle/{}", at.time.ticks()), at, kind)
    }

    pub fn refresh(&mut self, cause: &SpecialEvent, duration: Time) -> SpecialEvent {
        let at = cause.after();
        let expires = at.time + duration;
        if let Some(window) = &mut self.window {
            window.expires = window.expires.max(expires);
            return cause.child(
                "refresh",
                at,
                SpecialKind::FieldRefreshed {
                    until: window.expires,
                },
            );
        }
        let event = cause.child("create", at, SpecialKind::FieldCreated { until: expires });
        self.reward_until = at.time + Time::ms(4000);
        self.count = 0;
        self.window = Some(Window {
            cause: event.clone(),
            expires,
            settle: self.reward_until,
            pending: 0,
        });
        event
    }

    pub fn record(&mut self, e: &Contact) -> Option<SpecialEvent> {
        let window = self.window.as_mut()?;
        if e.at.time < self.ready[e.role] {
            return None;
        }
        self.ready[e.role] = e.at.time + Time::ms(100);
        window.pending = (window.pending + 1).min(12);
        Some(SpecialEvent::contact(
            e,
            "record",
            5,
            SpecialKind::FieldRecorded {
                count: window.pending,
            },
        ))
    }
}
