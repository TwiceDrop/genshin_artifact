use super::{position, CatalogProjection, Impact, ImpactKind, SpecialEvent, SpecialKind};
use crate::timeline::{Contact, Target, Time};

/// Hydro ownership is per target. Harmony count, cooldown, and participants
/// belong to the encounter. A new reaction during cooldown still counts.
pub(super) struct Moon {
    water: Vec<Vec<f64>>,
    contributors: Vec<bool>,
    pub count: u8,
    pub last: Option<Time>,
    pub expires: Time,
    pub domain_double: bool,
}

impl Moon {
    pub fn new(actors: usize, targets: usize) -> Self {
        Self {
            water: vec![vec![0.0; actors]; targets],
            contributors: vec![false; actors],
            count: 0,
            last: None,
            expires: Time::ms(0),
            domain_double: false,
        }
    }

    pub fn advance(&mut self, elapsed: f64, targets: &[Target]) {
        for (water, target) in self.water.iter_mut().zip(targets) {
            let decay = target.hydro.decay * elapsed;
            for amount in &mut *water {
                *amount = (*amount - decay).max(0.0);
            }
            sync_water(water, target.hydro.amount);
        }
    }

    pub fn attach(&mut self, e: &Contact) {
        let amount = &mut self.water[e.target][e.role];
        *amount = amount.max(e.gauge * 0.8);
    }

    pub fn react(
        &mut self,
        e: &Contact,
        target: &mut Target,
        events: &mut Vec<SpecialEvent>,
    ) -> Option<SpecialEvent> {
        let aura = &mut target.hydro.amount;
        if *aura == 0.0 {
            return None;
        }
        let water = &mut self.water[e.target];
        sync_water(water, *aura);
        self.contributors[e.role] = true;
        for (member, amount) in self.contributors.iter_mut().zip(&*water) {
            *member |= *amount > 0.0;
        }
        let contributors: Vec<_> = self
            .contributors
            .iter()
            .enumerate()
            .filter_map(|(i, &active)| active.then_some(i))
            .collect();
        let consumed = aura.min(0.5 * e.gauge);
        *aura -= consumed;
        sync_water(water, *aura);
        self.count = (self.count + 1).min(6);
        let fact = SpecialEvent::contact(
            e,
            "lunar",
            11,
            SpecialKind::LunarCrystallize {
                count: self.count,
                contributors: contributors.clone(),
                consumed,
            },
        );
        let now = e.at.time;
        let active = now < self.expires;
        let ready = self.last.is_none_or(|last| now >= last + Time::frames(37));
        let play = active && ready && self.count >= 3;
        if !active || play {
            // A contact that reopens expired cages cannot simultaneously
            // trigger a harmony. It retains the accumulated encounter count.
            self.expires = now + Time::ms(9000);
        }
        let harmony = play.then(|| {
            self.last = Some(now);
            self.count -= 3;
            self.contributors.fill(false);
            fact.child(
                "harmony",
                fact.after(),
                SpecialKind::Harmony { contributors },
            )
        });
        events.push(fact);
        harmony
    }
}

// A reaction spends the same amount from every live layer, rather than
// splitting consumption across contributors or removing just one owner.
fn sync_water(water: &mut [f64], actual: f64) {
    let spent = water.iter().copied().fold(actual, f64::max) - actual;
    for amount in water {
        *amount = (*amount - spent).max(0.0);
    }
}

pub(super) fn launches(
    cause: &SpecialEvent,
    contributors: &[usize],
    domain_double: bool,
) -> [SpecialEvent; 3] {
    [13_u8, 25, 37].map(|frame| {
        let at = position(cause.at.time + Time::frames(frame.into()), -1);
        cause.child(
            &format!("launch/{frame}"),
            at,
            SpecialKind::Launch {
                frame,
                contributors: contributors.to_vec(),
                domain_double,
            },
        )
    })
}

pub(super) fn impact(
    launch: &SpecialEvent,
    contributors: &[usize],
    domain_double: bool,
    catalog: Option<CatalogProjection>,
) -> SpecialEvent {
    launch.child(
        "impact",
        position(launch.at.time + Time::frames(10), -1),
        SpecialKind::Hit(Impact {
            kind: ImpactKind::Harmony,
            snapshot: launch.at,
            contributors: contributors.to_vec(),
            coefficient: 1.6,
            domain_double,
            catalog,
        }),
    )
}
