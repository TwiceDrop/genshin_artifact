//! Lunar crystallize and stellar reaction events.

mod damage;
mod event;
mod field;
mod linnea;
mod mitya;
mod moon;
mod wind;

use crate::timeline::{Contact, Element, Outcome, Position, Target, Time};
use event::position;
use field::Polestar;
use linnea::Catalog;
use mitya::Mitya;
use moon::Moon;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wind::Wind;

pub(crate) use damage::direct_damage_with_base_addend;
pub use damage::{direct_damage, Contribution, Contributor, Damage, DirectKind, Modifiers};
pub use event::{Impact, ImpactKind, SpecialEvent, SpecialKind};
pub use linnea::{CatalogProjection, LinneaConfig, Shot};
pub use mitya::{BeaconGrant, CoreMode, MityaConfig, MityaState};

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecialResources {
    pub mitya: Option<MityaConfig>,
    pub linnea: Option<LinneaConfig>,
}

/// The party registry selects these mechanics when the rotation is built.
/// `enhanced` is Anastasya's fourth ascension. `replace_prism` routes field
/// creation to the resource owner instead of the conducting contact.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub lunar: bool,
    pub conduct: bool,
    pub swirl: bool,
    pub enhanced: bool,
    pub replace_prism: bool,
}

#[derive(Debug, Copy, Clone, PartialEq, Serialize)]
pub struct SpecialState {
    pub mitya: Option<MityaState>,
    pub catalog_mean: Option<f64>,
    pub field_active: bool,
    pub pending: u8,
    pub radiance: bool,
    pub count: u8,
    pub coefficient: f64,
    pub element_bonus: f64,
    pub physical_res_minus: f64,
    pub moon_count: u8,
    pub moon_cages: bool,
    pub last_harmony: Option<Time>,
    pub selenic_descent: bool,
    pub swirl_radiance: bool,
    pub swirl_coefficient: f64,
    pub vortex_count: u8,
    pub wandering_active: bool,
    pub wandering_anemo_shred: bool,
}

/// One encounter, owned by one equipment candidate. The timeline advances
/// target auras first, then calls `before` once and `on_application` per target.
pub struct Special {
    actors: Vec<Element>,
    rules: Rules,
    clock: Time,
    field: Polestar,
    field_before_contact: bool,
    mitya: Option<Mitya>,
    catalog: Option<Catalog>,
    moon: Moon,
    wind: Wind,
    delayed: BTreeMap<Position, Vec<SpecialEvent>>,
    events: Vec<SpecialEvent>,
}

impl Special {
    pub fn new(rules: Rules, actors: Vec<Element>, target_count: usize) -> Self {
        Self {
            rules,
            clock: Time::ms(0),
            field: Polestar::new(actors.len()),
            field_before_contact: false,
            mitya: None,
            catalog: None,
            moon: Moon::new(actors.len(), target_count),
            wind: Wind::new(actors.len(), target_count, rules.enhanced),
            actors,
            delayed: BTreeMap::new(),
            events: Vec::new(),
        }
    }

    pub fn with_resources(mut self, resources: SpecialResources) -> Result<Self, String> {
        if self.rules.replace_prism && resources.mitya.is_none() {
            return Err(
                "timeline.mitya: prism replacement requires the beacon owner's configuration"
                    .into(),
            );
        }
        if let Some(config) = resources.mitya {
            if !self.rules.replace_prism || !self.rules.conduct {
                return Err(
                    "timeline.mitya: requires stellar conduct and prism replacement".into(),
                );
            }
            if self.actors.get(config.role) != Some(&Element::Electro) {
                return Err("timeline.mitya.role: expected an Electro party member".into());
            }
            if config.constellation > 6 {
                return Err("timeline.mitya.constellation: outside 0..=6".into());
            }
            self.mitya = Some(Mitya::new(config));
        }
        if let Some(config) = resources.linnea {
            if !self.rules.lunar {
                return Err("timeline.linnea: requires lunar crystallize".into());
            }
            if self.actors.get(config.role) != Some(&Element::Geo) {
                return Err("timeline.linnea.role: expected a Geo party member".into());
            }
            if config.constellation > 6 {
                return Err("timeline.linnea.constellation: outside 0..=6".into());
            }
            if config.constellation >= 1 {
                self.catalog = Some(Catalog::new(config));
            }
        }
        Ok(self)
    }

    pub fn next_timer(&self) -> Option<Position> {
        [
            self.field.next(),
            self.mitya.as_ref().and_then(Mitya::next),
            self.wind.next(),
            self.delayed.keys().next().copied(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub fn before(&mut self, at: Position, targets: &[Target]) {
        if self.rules.lunar {
            self.moon.advance((at.time - self.clock).seconds(), targets);
        }
        if self.rules.swirl {
            self.wind.advance((at.time - self.clock).seconds(), targets);
        }
        while let Some(due) = self.next_timer().filter(|&next| next <= at) {
            if self.field.next() == Some(due) {
                self.events
                    .push(self.field.advance(due, self.rules.enhanced));
            }
            if self.wind.next() == Some(due) {
                self.events.extend(self.wind.burst(due));
            }
            if let Some(mitya) = self.mitya.as_mut().filter(|m| m.next() == Some(due)) {
                let gain = mitya.tick();
                self.events
                    .push(self.field.refresh(&gain, mitya.lifetime()));
                self.events.push(gain);
            }
            if let Some(scheduled) = self.delayed.remove(&due) {
                for event in scheduled {
                    if matches!(event.kind, SpecialKind::Harmony { .. }) {
                        if let Some(catalog) = &mut self.catalog {
                            self.events.push(catalog.grant_harmony(&event));
                        }
                    }
                    if let SpecialKind::Launch {
                        contributors,
                        domain_double,
                        ..
                    } = &event.kind
                    {
                        // Advance the finite catalogue at launch. A cast,
                        // another projectile or a direct hit may have spent
                        // stacks since the original harmony.
                        let catalog = self.catalog.as_mut().map(|state| {
                            let (shots, change) =
                                state.launch(&event, contributors, *domain_double);
                            self.events.push(change);
                            shots
                        });
                        let hit = moon::impact(&event, contributors, *domain_double, catalog);
                        self.delayed.entry(hit.at).or_default().push(hit);
                    }
                    self.events.push(event);
                }
            }
        }
        self.clock = at.time;
        self.field_before_contact = self.field.active();
    }

    pub fn on_application(&mut self, e: &Contact, outcome: Outcome, target: &mut Target) {
        if self.rules.swirl {
            if e.element == Element::Cryo {
                self.wind.record(e, outcome, target, self.actors[e.role]);
            } else if e.element == Element::Anemo && target.cryo_affected() {
                let (fact, hit) = self.wind.react(e, target, self.rules.enhanced);
                self.delayed.entry(hit.at).or_default().push(hit);
                if self.wind.count() == 6 {
                    self.events.extend(self.wind.burst(fact.after()));
                }
                self.events.push(fact);
            }
        }
        if self.rules.lunar {
            if e.element == Element::Hydro && outcome.attached {
                self.moon.attach(e);
            } else if e.element == Element::Geo {
                if let Some(harmony) = self.moon.react(e, target, &mut self.events) {
                    if let SpecialKind::Harmony { contributors } = &harmony.kind {
                        self.projectiles(&harmony, contributors);
                    }
                    // Capture the domain and owners on the triggering contact.
                    // Wait for the harmony step to grant catalogue stacks so a
                    // second hit at the original position cannot spend them.
                    self.delayed.entry(harmony.at).or_default().push(harmony);
                }
            }
        }
        if self.rules.conduct && outcome.conducted {
            let fact = SpecialEvent::contact(e, "stellar-conduct", 3, SpecialKind::StellarConduct);
            if !self.rules.replace_prism {
                self.events.push(self.field.refresh(&fact, Time::ms(6000)));
            } else if let Some(mitya) = &mut self.mitya {
                mitya.start(&fact);
            }
            self.events.push(fact);
        }
        // Check the original contact, not the preceding target of a multi-hit.
        if self.field_before_contact && matches!(e.element, Element::Cryo | Element::Electro) {
            self.events.extend(self.field.record(e));
        }
    }

    pub fn enable_wandering(&mut self, duration: Time) {
        self.wind.support(self.clock, duration);
    }

    /// The character runtime has already checked Columbina's talent and the
    /// active domain. The flag is captured once at harmony, not at impact.
    pub fn set_domain_double(&mut self, enabled: bool) {
        self.moon.domain_double = enabled;
    }

    /// Also used for a separate set of projectiles from Linnea's hammer.
    pub fn projectiles(&mut self, cause: &SpecialEvent, contributors: &[usize]) {
        for shot in moon::launches(cause, contributors, self.moon.domain_double) {
            self.delayed.entry(shot.at).or_default().push(shot);
        }
    }

    pub fn grant_linnea_skill(&mut self) {
        if let Some(catalog) = &mut self.catalog {
            catalog.grant(self.clock, 6);
        }
    }

    /// One call per actual target of a direct lunar crystallize hit.
    pub fn spend_lunar_direct(&mut self, mega: bool) -> f64 {
        self.catalog
            .as_mut()
            .map_or(0.0, |state| state.direct(self.clock, mega))
    }

    /// The character package supplies the actual duration of the current core.
    pub fn set_mitya_core(&mut self, mode: CoreMode, until: Time) {
        self.mitya
            .as_mut()
            .expect("Mitya's character runtime")
            .set_core(mode, until);
    }

    /// Only consume live beacons. The character runtime resolves refunds and C4.
    pub fn spend_beacons(&mut self, n: u8) -> u8 {
        self.mitya
            .as_mut()
            .expect("Mitya's character runtime")
            .spend(self.clock, n)
    }

    /// Grants from a cast or a resolved refund share the generation path.
    pub fn grant_beacons(&mut self, id: &str, at: Position, source: BeaconGrant) {
        let mitya = self.mitya.as_mut().expect("Mitya's character runtime");
        let gain = mitya.gain(id, at, source);
        self.events
            .push(self.field.refresh(&gain, mitya.lifetime()));
        self.events.push(gain);
    }

    pub fn state(&self) -> SpecialState {
        let reward = self.field.reward(self.clock);
        let count = reward.unwrap_or(0);
        SpecialState {
            mitya: self.mitya.as_ref().map(|m| m.state(self.clock)),
            catalog_mean: self.catalog.as_ref().map(|c| c.remaining(self.clock)),
            field_active: self.field.active(),
            pending: self.field.pending(),
            radiance: reward.is_some(),
            count,
            coefficient: conduct_coefficient(count, self.rules.enhanced),
            element_bonus: reward.map_or(0.0, element_bonus),
            physical_res_minus: if reward.is_some() { 0.4 } else { 0.0 },
            moon_count: self.moon.count,
            moon_cages: self.clock < self.moon.expires,
            last_harmony: self.moon.last,
            selenic_descent: self
                .moon
                .last
                .is_some_and(|t| self.clock < t + Time::ms(4000)),
            swirl_radiance: reward.is_none() && self.clock < self.wind.radiant_until,
            swirl_coefficient: self.wind.coefficient,
            vortex_count: self.wind.count(),
            wandering_active: self.wind.wandering(self.clock),
            wandering_anemo_shred: self.clock < self.wind.shred_until,
        }
    }

    pub fn drain_events(&mut self) -> Vec<SpecialEvent> {
        let mut events = std::mem::take(&mut self.events);
        events.sort_by_key(|e| e.at);
        events
    }
}

/// The Polestar field only upgrades a nonzero record. Its actual record
/// (0..=12) still determines the Cryo and Electro DMG bonus.
pub fn conduct_coefficient(stacks: u8, enhanced: bool) -> f64 {
    if stacks == 0 {
        1.0
    } else {
        let tier = (stacks + u8::from(enhanced)).min(12);
        f64::from(28 + tier) / 20.0
    }
}

pub fn element_bonus(stacks: u8) -> f64 {
    if stacks == 0 {
        0.2
    } else {
        f64::from(28 + stacks) / 100.0
    }
}
