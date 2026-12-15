use kuutar_core::{
    reaction::{level_base, resistance},
    special::{
        direct_damage, Contributor, DirectKind, Modifiers, Rules, Special, SpecialEvent,
        SpecialKind,
    },
    timeline::{
        Contact,
        Element::{self, *},
        Position, Target, Time,
    },
};

const RULES: Rules = Rules {
    lunar: true,
    conduct: true,
    swirl: true,
    enhanced: false,
    replace_prism: false,
};

fn pos(time: Time, root: i32) -> Position {
    Position {
        time,
        root,
        order: 0,
        step: 0,
    }
}

struct Replay {
    special: Special,
    targets: Vec<Target>,
    clock: Time,
    root: i32,
    events: Vec<SpecialEvent>,
}

impl Replay {
    fn new(rules: Rules, actors: Vec<Element>, target_count: usize) -> Self {
        Self {
            special: Special::new(rules, actors, target_count),
            targets: (0..target_count).map(|_| Target::default()).collect(),
            clock: Time::ms(0),
            root: 0,
            events: Vec::new(),
        }
    }

    fn advance(&mut self, at: Position) {
        for target in &mut self.targets {
            target.advance(self.clock, at.time);
        }
        self.clock = at.time;
        self.special.before(at, &self.targets);
        self.events.extend(self.special.drain_events());
    }

    fn until(&mut self, time: Time) {
        self.root += 1;
        let at = pos(time, self.root);
        while let Some(timer) = self.special.next_timer().filter(|timer| *timer <= at) {
            self.advance(timer);
        }
        self.advance(at);
    }

    fn apply(&mut self, ms: u64, role: usize, element: Element, gauge: f64, ids: &[usize]) {
        self.until(Time::ms(ms));
        for &target in ids {
            let e = Contact {
                id: format!("contact/{}", self.root),
                at: pos(self.clock, self.root),
                role,
                target,
                element,
                gauge,
            };
            let outcome = self.targets[target].apply(&e, true, true);
            self.special
                .on_application(&e, outcome, &mut self.targets[target]);
        }
        self.events.extend(self.special.drain_events());
    }
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

fn stats() -> Modifiers {
    Modifiers {
        mastery: 500.0,
        base_bonus: 0.25,
        reaction_bonus: 0.3,
        multiplier: 1.5,
        flat: 1000.0,
        elevation: 0.2,
        critical_rate: 0.5,
        critical_damage: 1.0,
    }
}

#[test]
fn direct_skill_scales_only_its_body_then_elevates_the_flat_bonus_too() {
    // 1,000 base -> 7,500 lunar body; +1,000 flat, +20% elevation, 10% RES.
    let lunar = direct_damage(DirectKind::LunarCrystallize, 1000.0, stats(), 0.1);
    close(lunar.non_critical, 9180.0);
    close(lunar.critical, 18360.0);
    close(lunar.expectation, 13770.0);
    let star = direct_damage(
        DirectKind::StellarConduct { coefficient: 1.55 },
        1000.0,
        stats(),
        0.1,
    );
    close(star.non_critical, 8926.875);
    let only_flat = Modifiers {
        multiplier: 0.0,
        critical_rate: 1.5,
        ..stats()
    };
    close(
        direct_damage(
            DirectKind::StellarSwirl { coefficient: 1.1 },
            1000.0,
            only_flat,
            -0.2,
        )
        .expectation,
        2640.0,
    );
    close(resistance(0.75), 0.25);
    close(resistance(1.0), 0.2);
    close(level_base(1), 17.165605545043945);
    close(level_base(90), 1446.8535);
    close(level_base(95), 1561.468);
    close(level_base(100), 1674.8092);
}

#[test]
fn field_records_one_contact_per_source_and_settles_before_equal_time_refresh() {
    let mut r = Replay::new(RULES, vec![Electro, Cryo, Cryo, Cryo], 2);
    r.apply(0, 0, Electro, 1.0, &[0, 1]);
    r.apply(1000, 1, Cryo, 1.0, &[0, 1]);
    assert_eq!(r.special.state().pending, 0);
    r.apply(2000, 2, Cryo, 1.0, &[0, 1]);
    r.apply(2050, 2, Cryo, 1.0, &[0]);
    r.apply(2050, 3, Cryo, 1.0, &[0]);
    r.apply(2100, 2, Cryo, 1.0, &[0]);
    assert_eq!(r.special.state().pending, 3);
    r.apply(5000, 0, Electro, 1.0, &[0]);
    let state = r.special.state();
    assert_eq!((state.count, state.pending), (3, 1));
    close(state.coefficient, 1.55);
    close(state.element_bonus, 0.31);
    close(state.physical_res_minus, 0.4);
    r.until(Time::ms(9000));
    close(r.special.state().coefficient, 1.45);
    r.until(Time::ms(11000));
    assert!(!r.special.state().field_active && r.special.state().radiance);
    r.until(Time::ms(13000));
    assert!(!r.special.state().radiance);
    assert_eq!(
        r.events
            .iter()
            .filter(|e| e.kind == SpecialKind::StellarConduct)
            .count(),
        3
    );
    assert!(!r.events.iter().any(|e| e.hit_element().is_some()));
}

#[test]
fn enhanced_coefficient_does_not_inflate_recorded_stacks_or_element_bonus() {
    let enhanced = Rules {
        enhanced: true,
        ..RULES
    };
    let mut r = Replay::new(enhanced, vec![Cryo, Electro], 1);
    r.apply(0, 0, Cryo, 1.0, &[0]);
    r.apply(0, 1, Electro, 1.0, &[0]);
    close(r.special.state().coefficient, 1.0);
    close(r.special.state().element_bonus, 0.2);
    r.apply(100, 1, Electro, 1.0, &[0]);
    r.until(Time::ms(4000));
    close(r.special.state().coefficient, 1.5);
    close(r.special.state().element_bonus, 0.29);
    r.apply(4100, 0, Cryo, 1.0, &[0]);
    for ms in (4200..=5500).step_by(100) {
        r.apply(ms, 0, Cryo, 1.0, &[0]);
    }
    r.until(Time::ms(8000));
    assert_eq!(r.special.state().count, 12);
    close(r.special.state().coefficient, 2.0);
    close(r.special.state().element_bonus, 0.4);
}

#[test]
fn replacement_reacts_immediately_but_only_a_beacon_starts_the_clock() {
    use kuutar_core::special::{MityaConfig, SpecialResources};
    let rules = Rules {
        replace_prism: true,
        ..RULES
    };
    let mut r = Replay::new(rules, vec![Cryo, Electro], 1);
    r.special = r
        .special
        .with_resources(SpecialResources {
            mitya: Some(MityaConfig {
                role: 1,
                constellation: 0,
                talent1: true,
                talent4: true,
            }),
            linnea: None,
        })
        .unwrap();
    r.apply(0, 0, Cryo, 1.0, &[0]);
    r.apply(0, 1, Electro, 1.0, &[0]);
    assert_eq!(r.events[0].kind, SpecialKind::StellarConduct);
    assert!(!r.special.state().field_active);
    r.until(Time::ms(1501));
    assert!(r.special.state().field_active);
    r.apply(2000, 0, Cryo, 1.0, &[0]);
    r.apply(3000, 1, Electro, 1.0, &[0]);
    r.until(Time::ms(5500));
    assert_eq!(r.special.state().count, 2);
    r.until(Time::ms(16000));
    assert!(!r.special.state().field_active);
}

#[test]
fn lunar_tracks_contributors_across_contacts_and_uses_three_launch_snapshots() {
    let mut r = Replay::new(RULES, vec![Hydro, Hydro, Geo, Geo], 2);
    r.apply(0, 0, Hydro, 1.0, &[0]);
    r.apply(0, 1, Hydro, 2.0, &[1]);
    r.apply(0, 2, Geo, 1.0, &[0, 1]);
    close(r.targets[0].hydro.amount, 0.3);
    close(r.targets[1].hydro.amount, 1.1);
    r.apply(100, 3, Geo, 1.0, &[1]);
    assert_eq!(r.special.state().moon_count, 0);
    r.until(Time::ms(100));
    let harmony = r
        .events
        .iter()
        .find(|e| matches!(e.kind, SpecialKind::Harmony { .. }))
        .unwrap();
    assert_eq!(
        harmony.kind,
        SpecialKind::Harmony {
            contributors: vec![0, 1, 2, 3]
        }
    );
    assert_eq!(harmony.targets, [1]);
    assert_eq!(harmony.role, 3);
    r.until(Time::ms(100) + Time::frames(46));
    assert_eq!(
        r.events
            .iter()
            .filter(|e| e.hit_element() == Some(Geo))
            .count(),
        2
    );
    r.until(Time::ms(100) + Time::frames(47));
    let launches: Vec<_> = r
        .events
        .iter()
        .filter(|e| matches!(e.kind, SpecialKind::Launch { .. }))
        .collect();
    let hits: Vec<_> = r
        .events
        .iter()
        .filter(|e| e.hit_element() == Some(Geo))
        .collect();
    assert_eq!((launches.len(), hits.len()), (3, 3));
    for (i, frame) in [13, 25, 37].into_iter().enumerate() {
        assert_eq!(launches[i].at.time, Time::ms(100) + Time::frames(frame));
        assert_eq!(hits[i].at.time, Time::ms(100) + Time::frames(frame + 10));
        assert_eq!(hits[i].parent, launches[i].id);
        assert_eq!(hits[i].application(), None);
        assert_eq!(hits[i].targets, [1]);
        let SpecialKind::Hit(impact) = &hits[i].kind else {
            unreachable!()
        };
        assert_eq!(impact.snapshot, launches[i].at);
    }
    let SpecialKind::Hit(impact) = &hits[0].kind else {
        unreachable!()
    };
    let rows = impact.contributions(
        &hits[0].targets,
        hits[0].at,
        |role, _, _| Contributor {
            actor_id: ["b", "a", "d", "c"][role],
            level: 90,
            defense: 0.0,
            modifiers: Modifiers {
                base_bonus: -1.0,
                flat: 100.0,
                elevation: 0.0,
                ..stats()
            },
        },
        |_, _, _, _| 0.0,
    );
    // 0..4 crits give 100, 160, 190, 195 and 200 with binomial weights
    // 1, 4, 6, 4, 1. Equal contributions are ordered by stable actor id.
    close(rows.iter().map(|c| c.damage.expectation).sum(), 178.75);
    let first = rows.iter().find(|c| c.role == 1).unwrap();
    close(first.damage.non_critical, 60.0);
    close(first.damage.expectation, 70.625);
    r.until(Time::ms(9100));
    assert!(!r.special.state().moon_cages);
}

#[test]
fn lunar_cooldown_needs_a_fresh_contact_and_spent_water_no_longer_contributes() {
    let mut r = Replay::new(RULES, vec![Hydro, Hydro, Geo], 1);
    r.apply(0, 0, Hydro, 1.0, &[0]);
    r.apply(0, 1, Hydro, 2.0, &[0]);
    for _ in 0..3 {
        r.apply(0, 2, Geo, 1.0, &[0]);
    }
    r.apply(0, 2, Geo, 1.0, &[0]);
    r.apply(100, 1, Hydro, 2.0, &[0]);
    r.apply(100, 2, Geo, 1.0, &[0]);
    r.apply(200, 2, Geo, 1.0, &[0]);
    r.until(Time::frames(37));
    assert_eq!(r.special.state().moon_count, 3);
    assert_eq!(r.special.state().last_harmony, Some(Time::ms(0)));
    r.apply(617, 2, Geo, 1.0, &[0]);
    r.until(Time::ms(617));
    let plays: Vec<_> = r
        .events
        .iter()
        .filter_map(|e| {
            if let SpecialKind::Harmony { contributors } = &e.kind {
                Some(contributors.clone())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(plays, [vec![0, 1, 2], vec![1, 2]]);
    assert_eq!(r.special.state().moon_count, 1);
}

#[test]
fn initial_wind_and_vortex_have_independent_snapshots_and_rerank_each_crit_outcome() {
    let mut r = Replay::new(RULES, vec![Cryo, Anemo, Cryo], 1);
    r.apply(0, 0, Cryo, 1.0, &[0]);
    r.apply(100, 1, Anemo, 1.0, &[0]);
    r.until(Time::ms(149));
    assert!(!r.events.iter().any(|e| e.hit_element().is_some()));
    r.until(Time::ms(150));
    let wind = r
        .events
        .iter()
        .find(|e| e.hit_element() == Some(Anemo))
        .unwrap();
    assert!(wind.application().is_none());
    let SpecialKind::Hit(initial) = &wind.kind else {
        unreachable!()
    };
    let scores = initial.contributions(
        &wind.targets,
        wind.at,
        |role, target, at| {
            assert_eq!((target, at.time), (0, Time::ms(100)));
            Contributor {
                actor_id: ["a", "b"][role],
                level: 90,
                defense: 0.0,
                modifiers: Modifiers {
                    base_bonus: -1.0,
                    flat: [100.0, 80.0][role],
                    elevation: 0.0,
                    critical_damage: [1.0, 2.0][role],
                    ..stats()
                },
            }
        },
        |_, target, element, at| {
            assert_eq!((target, element, at.time), (0, Anemo, Time::ms(150)));
            0.0
        },
    );
    // Four equally likely sums: 84, 144, 174, 204. The second actor
    // outranks the first only when it crits, regardless of the first roll.
    assert_eq!(scores.len(), 2);
    close(scores[0].damage.expectation, 67.5);
    close(scores[1].damage.expectation, 84.0);
    close(scores[0].damage.non_critical, 60.0);
    close(scores[1].damage.critical, 144.0);
    r.until(Time::ms(100) + Time::frames(180));
    assert_eq!(r.special.state().vortex_count, 1);
    r.until(Time::ms(100) + Time::frames(181));
    let burst = r
        .events
        .iter()
        .find(|e| e.hit_element() == Some(Cryo))
        .unwrap();
    assert_eq!(burst.application(), Some((Cryo, 1.0)));
    let SpecialKind::Hit(hit) = &burst.kind else {
        unreachable!()
    };
    assert_eq!(hit.contributors, [0, 1]);
    assert_eq!(hit.snapshot.time, burst.at.time);
    close(hit.coefficient, 2.0);
}

#[test]
fn enhanced_vortex_counts_one_creation_across_foes_and_explodes_at_six() {
    let mut r = Replay::new(
        Rules {
            enhanced: true,
            ..RULES
        },
        vec![Cryo, Anemo, Anemo],
        2,
    );
    r.special.enable_wandering(Time::ms(16000));
    r.apply(0, 0, Cryo, 2.0, &[0, 1]);
    r.apply(0, 1, Anemo, 1.0, &[0, 1]);
    assert_eq!(r.special.state().vortex_count, 2);
    r.apply(100, 2, Anemo, 1.0, &[0, 1]);
    assert_eq!(r.special.state().vortex_count, 4);
    r.apply(200, 2, Anemo, 1.0, &[0, 1]);
    assert_eq!(r.special.state().vortex_count, 0);
    let burst = r
        .events
        .iter()
        .find(|e| e.hit_element() == Some(Cryo))
        .unwrap();
    assert_eq!((burst.role, burst.at.time), (2, Time::ms(200)));
    assert_eq!(burst.targets, [0, 1]);
    let SpecialKind::Hit(hit) = &burst.kind else {
        unreachable!()
    };
    assert_eq!(hit.contributors, [0, 1, 2]);
    close(hit.coefficient, 3.3);
    r.until(Time::ms(5199));
    assert!(r.special.state().wandering_active);
    r.until(Time::ms(5200));
    assert!(!r.special.state().wandering_active && r.special.state().wandering_anemo_shred);
    r.until(Time::ms(6200));
    assert!(!r.special.state().wandering_anemo_shred && r.special.state().swirl_radiance);
    r.until(Time::ms(12200));
    assert!(!r.special.state().swirl_radiance);
    assert_eq!(
        r.events
            .iter()
            .filter(|e| e.hit_element() == Some(Cryo))
            .count(),
        1
    );
}
