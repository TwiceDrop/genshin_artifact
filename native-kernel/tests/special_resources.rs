use mona_native::special::{
    BeaconGrant, Contributor, CoreMode, LinneaConfig, MityaConfig, Modifiers, Rules, Special,
    SpecialKind, SpecialResources,
};
use mona_native::timeline::{
    Action, ActionKind, Application, Contact,
    Element::{self, *},
    Encounter, EndHit, EventKind, Position, Target, Time,
};

const RULES: Rules = Rules {
    lunar: true,
    conduct: true,
    swirl: false,
    enhanced: false,
    replace_prism: true,
};

const MITYA: MityaConfig = MityaConfig {
    role: 1,
    constellation: 0,
    talent1: true,
    talent4: true,
};

fn position(ms: u64, root: i32) -> Position {
    Position {
        time: Time::ms(ms),
        root,
        order: 0,
        step: 0,
    }
}

fn action(id: &str, ms: u64, role: usize, element: Element, gauge: f64) -> Action {
    Action {
        id: id.into(),
        part: "main".into(),
        at: position(ms, 10),
        role,
        targets: vec![0],
        enabled: true,
        kind: ActionKind::Apply {
            element,
            application: Application { gauge, icd: None },
        },
    }
}

fn party() -> Encounter {
    Encounter {
        actors: [Cryo, Electro, Geo, Hydro],
        initial_active: 0,
        freezable: vec![true],
        blizzard_strayer: [false; 4],
        end: Time::ms(5500),
        end_hit: EndHit::Include,
        special: RULES,
    }
}

#[test]
fn replacement_refresh_extends_generation_without_moving_its_first_tick() {
    let actions = [
        action("ice", 0, 0, Cryo, 1.0),
        action("first", 100, 1, Electro, 1.0),
        action("ice2", 1600, 0, Cryo, 1.0),
        action("extend", 2100, 1, Electro, 1.0),
    ];
    let resources = SpecialResources {
        mitya: Some(MITYA),
        linnea: None,
    };
    let replay = party().replay_with_resources(&actions, resources).unwrap();
    let gains = replay
        .events
        .iter()
        .filter_map(|event| {
            if let EventKind::Special(SpecialKind::BeaconGained { before, after, .. }) = event.kind
            {
                assert_eq!(event.role, 1);
                Some((event.at.time, before, after))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(
        gains,
        [
            (Time::ms(1600), 0, 1),
            (Time::ms(3100), 1, 2),
            (Time::ms(4600), 2, 3)
        ]
    );
    // 1.6 s Cryo precedes the first beacon at the same time. Only the
    // 2.1 s contact belongs to the field's first four-second record.
    assert_eq!(replay.special.pending, 1);
    assert_eq!(replay.special.mitya.unwrap().crit_stacks, 3);
    assert_eq!(
        replay,
        party().replay_with_resources(&actions, resources).unwrap()
    );
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

fn resource_party(mitya: Option<MityaConfig>, linnea: Option<LinneaConfig>) -> Special {
    Special::new(
        Rules {
            replace_prism: mitya.is_some(),
            ..RULES
        },
        party().actors.to_vec(),
        1,
    )
    .with_resources(SpecialResources { mitya, linnea })
    .unwrap()
}

fn attach(engine: &mut Special, targets: &mut [Target], role: usize, gauge: f64, root: i32) {
    let e = Contact {
        id: format!("contact/{root}"),
        role,
        at: position(0, root),
        target: 0,
        element: party().actors[role],
        gauge,
    };
    engine.before(e.at, targets);
    let outcome = targets[0].apply(&e, true, true);
    engine.on_application(&e, outcome, &mut targets[0]);
}

#[test]
fn overloaded_core_generates_four_beacons_and_expirations_do_not_share_a_clock() {
    let mut engine = resource_party(Some(MITYA), None);
    let mut targets = [Target::default()];
    engine.set_mitya_core(CoreMode::Overload, Time::ms(8000));
    attach(&mut engine, &mut targets, 0, 1.0, 1);
    attach(&mut engine, &mut targets, 1, 1.0, 2);
    engine.before(position(6001, 20), &targets);
    let state = engine.state().mitya.unwrap();
    assert_eq!((state.beacons, state.crit_stacks), (4, 4));
    engine.set_mitya_core(CoreMode::Steady, Time::ms(8000));
    engine.grant_beacons("burst", position(6001, 30), BeaconGrant::Burst);
    assert!(engine
        .drain_events()
        .iter()
        .any(|e| matches!(e.kind, SpecialKind::BeaconGained { overflow: 3, .. })));
    engine.before(position(16001, 20), &targets);
    let state = engine.state().mitya.unwrap();
    assert_eq!((state.beacons, state.crit_stacks, state.mode), (0, 4, None));
    engine.before(position(21001, 20), &targets);
    assert_eq!(engine.state().mitya.unwrap().crit_stacks, 0);
}

#[test]
fn beacon_consumption_keeps_the_original_expiry_and_critical_stacks() {
    let mut engine = resource_party(Some(MITYA), None);
    let targets = [Target::default()];
    engine.grant_beacons("burst", position(0, 1), BeaconGrant::Burst);
    engine.before(position(9999, 2), &targets);
    assert_eq!(engine.spend_beacons(1), 1);
    assert_eq!(engine.state().mitya.unwrap().beacons, 2);
    engine.before(position(10000, 3), &targets);
    assert_eq!(engine.spend_beacons(2), 0);
    assert_eq!(engine.state().mitya.unwrap().crit_stacks, 3);
    engine.grant_beacons("skill", position(10000, 4), BeaconGrant::Skill);
    assert_eq!(engine.spend_beacons(5), 1);
    assert_eq!(engine.spend_beacons(1), 0);
    assert_eq!(engine.state().mitya.unwrap().crit_stacks, 4);
}

const LINNEA: LinneaConfig = LinneaConfig {
    role: 2,
    constellation: 1,
};

#[test]
fn harmony_grants_once_and_launch_spends_one_stack_per_actual_contributor() {
    let actions = [
        action("water", 0, 3, Hydro, 2.0),
        action("stone1", 100, 2, Geo, 1.0),
        action("stone2", 200, 2, Geo, 1.0),
        action("stone3", 300, 2, Geo, 1.0),
    ];
    let mut battle = party();
    battle.special.replace_prism = false;
    let resources = SpecialResources {
        mitya: None,
        linnea: Some(LINNEA),
    };
    let replay = battle.replay_with_resources(&actions, resources).unwrap();
    let changes: Vec<_> = replay
        .events
        .iter()
        .filter_map(|e| {
            if let EventKind::Special(SpecialKind::CatalogChanged { remaining, .. }) = e.kind {
                assert_eq!(e.role, 2);
                Some((e.at.time, remaining))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        changes,
        [
            (Time::frames(18), 6.0),
            (Time::frames(31), 4.0),
            (Time::frames(43), 2.0),
            (Time::frames(55), 0.0)
        ]
    );
}

#[test]
fn a_double_launch_spends_real_stacks_before_the_following_two_launches() {
    let mut engine = resource_party(None, Some(LINNEA));
    let mut targets = [Target::default()];
    engine.set_domain_double(true);
    attach(&mut engine, &mut targets, 3, 2.0, 1);
    for root in 2..=4 {
        attach(&mut engine, &mut targets, 2, 1.0, root);
    }
    engine.set_domain_double(false);
    engine.before(position(1000, 10), &targets);
    let mut hits = Vec::new();
    for event in engine.drain_events() {
        let SpecialKind::Hit(hit) = event.kind else {
            continue;
        };
        let contributions = hit.contributions(
            &event.targets,
            event.at,
            |role, _, at| {
                assert_eq!(event.at.time, at.time + Time::frames(10));
                Contributor {
                    actor_id: ["ice", "lightning", "stone", "water"][role],
                    level: 90,
                    defense: if role == 2 { 1000.0 } else { 10.0 },
                    modifiers: Modifiers {
                        mastery: 0.0,
                        base_bonus: -1.0,
                        reaction_bonus: 0.0,
                        multiplier: 1.0,
                        flat: 0.0,
                        elevation: 0.0,
                        critical_rate: 0.0,
                        critical_damage: 0.0,
                    },
                }
            },
            |_, _, _, _| 0.0,
        );
        hits.push(
            contributions
                .iter()
                .map(|row| row.damage.expectation)
                .sum::<f64>(),
        );
    }
    // Two owners share six stacks. Every possible sequence spends exactly
    // three pairs. P(pair left for the last launch) = 0.67².
    assert_eq!(hits.len(), 3);
    near(hits[0], 897.75);
    near(hits[1], 824.2425);
    near(hits[2], 303.0075);
    near(hits.iter().sum(), 2025.0);
}

#[test]
fn c6_direct_and_harmony_share_the_same_catalog_and_expire_at_ten_seconds() {
    let mut engine = resource_party(
        None,
        Some(LinneaConfig {
            constellation: 6,
            ..LINNEA
        }),
    );
    let mut targets = [Target::default()];
    attach(&mut engine, &mut targets, 3, 2.0, 1);
    for root in 2..=4 {
        attach(&mut engine, &mut targets, 2, 1.0, root);
    }
    // Zibai's second burst hit shares (time, root, order, step=0) with
    // the first. The harmony caused by the first hit is still pending.
    let burst = position(0, 4);
    engine.before(burst, &targets);
    near(engine.spend_lunar_direct(false), 0.0);
    let harmony = Position { step: 12, ..burst };
    assert_eq!(engine.next_timer(), Some(harmony));
    engine.before(Position { step: 11, ..burst }, &targets);
    assert_eq!(engine.state().catalog_mean, Some(0.0));
    engine.before(harmony, &targets);
    assert_eq!(engine.state().catalog_mean, Some(18.0));
    // A Mega Hammer spends ten stacks before the first projectile launches.
    near(engine.spend_lunar_direct(true), 22.5);
    engine.before(position(220, 10), &targets);
    assert_eq!(engine.state().catalog_mean, Some(4.0));
    engine.before(position(420, 10), &targets);
    assert_eq!(engine.state().catalog_mean, Some(0.0));
    engine.before(position(1000, 10), &targets);
    engine.grant_linnea_skill();
    near(engine.spend_lunar_direct(false), 2.25);
    engine.before(position(10999, 10), &targets);
    assert_eq!(engine.state().catalog_mean, Some(4.0));
    engine.before(position(11000, 10), &targets);
    near(engine.spend_lunar_direct(false), 0.0);
}

#[test]
fn replacing_the_prism_without_its_resource_owner_is_an_explicit_error() {
    let err = party().replay(&[]).unwrap_err();
    assert!(err.contains("timeline.mitya"));
    let err = party()
        .replay_with_resources(
            &[],
            SpecialResources {
                mitya: Some(MityaConfig { role: 0, ..MITYA }),
                linnea: None,
            },
        )
        .unwrap_err();
    assert!(err.contains("timeline.mitya.role"));
}
