use kuutar_core::special::Rules;
use kuutar_core::timeline::{
    Action, ActionKind, Application, BubbleTiming, Encounter, EndHit, EventKind, Icd, ThawReason,
};
use kuutar_core::timeline::{Contact, Element, Frozen, Position, Target, Time};

fn near(value: f64, expected: f64) {
    assert!((value - expected).abs() < 1e-10, "{value} != {expected}");
}

fn contact(element: Element, gauge: f64) -> Contact {
    Contact {
        id: format!("{element:?}"),
        at: Position {
            time: Time::ms(0),
            root: 1,
            order: 0,
            step: 0,
        },
        role: usize::from(element == Element::Cryo),
        target: 0,
        element,
        gauge,
    }
}

#[test]
fn weak_cryo_freezes_only_one_unit_of_strong_water_and_thaws_after_209_frames() {
    let mut target = Target::default();
    assert!(
        target
            .apply(&contact(Element::Hydro, 2.0), true, false)
            .attached
    );
    let reaction = target.apply(&contact(Element::Cryo, 1.0), true, false);
    assert!(reaction.froze && !reaction.attached);
    near(target.hydro.amount, 0.6);
    near(target.cryo.amount, 0.0);
    near(target.frozen.amount, 2.0);
    target.advance(Time::ms(0), Time::frames(208));
    assert!(target.frozen.amount > 0.0);
    target.advance(Time::frames(208), Time::frames(209));
    assert_eq!(target.frozen.amount, 0.0);
    assert!(target.frozen.decay > Frozen::default().decay);
    assert_eq!(Time::ms(100), Time::frames(6));
}

#[test]
fn advancing_an_entire_window_agrees_with_an_independent_frame_loop() {
    for amount in [0.0, 1.6, 2.0, 3.2, 8.0] {
        let mut sample = Frozen {
            amount,
            decay: 1.0 / 150.0,
        };
        let mut expected = sample;
        for span in [20, 61, 100, 28, 1, 150, 420] {
            for _ in 0..span {
                if expected.amount > 0.0 {
                    expected.decay += 1.0 / 36000.0;
                    expected.amount = (expected.amount - expected.decay).max(0.0);
                } else {
                    expected.decay = (expected.decay - 1.0 / 18000.0).max(1.0 / 150.0);
                }
            }
            sample.advance(span);
            near(sample.amount, expected.amount);
            near(sample.decay, expected.decay);
        }
    }
}

#[test]
fn gauge_priority_preserves_hidden_water_and_the_original_decay_rate() {
    use Element::*;
    let mut target = Target::default();
    target.apply(&contact(Cryo, 1.0), true, true);
    target.advance(Time::ms(0), Time::ms(1000));
    target.apply(&contact(Cryo, 2.0), true, true);
    target.advance(Time::ms(1000), Time::ms(2000));
    near(target.cryo.amount, 1.5157894736842106);

    let mut target = Target::default();
    target.apply(&contact(Hydro, 2.0), true, true);
    target.apply(&contact(Cryo, 1.0), true, true);
    target.apply(&contact(Cryo, 1.0), true, true);
    near(target.frozen.amount, 2.0);
    near(target.hydro.amount, 0.0);
    target.apply(&contact(Cryo, 1.0), true, true);
    let reaction = target.apply(&contact(Electro, 1.0), true, true);
    assert!(reaction.conducted);
    near(target.cryo.amount, 0.0);
    near(target.frozen.amount, 1.8);

    let mut target = Target::default();
    target.apply(&contact(Hydro, 1.0), true, true);
    target.apply(&contact(Electro, 1.0), true, true);
    let outcome = target.apply(&contact(Cryo, 1.0), true, true);
    assert!(outcome.froze && outcome.conducted);
    near(target.electro.amount, 0.0);
    near(target.hydro.amount, 0.6);
    near(target.frozen.amount, 0.4);
}

fn encounter(end: Time) -> Encounter {
    Encounter {
        actors: [Element::Hydro, Element::Cryo, Element::Cryo, Element::Anemo],
        initial_active: 0,
        freezable: vec![true, false],
        blizzard_strayer: [false, false, true, false],
        end,
        end_hit: EndHit::Include,
        special: Rules {
            lunar: false,
            conduct: false,
            swirl: false,
            enhanced: false,
            replace_prism: false,
        },
    }
}

fn hit(name: &str, ms: u64, role: usize, element: Element, gauge: f64) -> Action {
    Action {
        id: name.to_owned(),
        part: "first".to_owned(),
        at: Position {
            time: Time::ms(ms),
            root: 20,
            order: 0,
            step: 0,
        },
        role,
        targets: vec![0, 1],
        enabled: true,
        kind: ActionKind::Hit {
            element,
            application: (gauge > 0.0).then_some(Application { gauge, icd: None }),
            impulse: true,
        },
    }
}

#[test]
fn icd_counts_only_real_contacts_per_source_group_and_target() {
    let mut events = Vec::new();
    for (i, time) in [0, 50, 100, 200, 300, 2400, 2500].iter().enumerate() {
        let mut event = hit(&format!("hit{i}"), *time, 1, Element::Cryo, 1.0);
        event.enabled = i != 1;
        if i == 3 {
            event.targets.pop();
        }
        event.kind = ActionKind::Apply {
            element: Element::Cryo,
            application: Application {
                gauge: 1.0,
                icd: Some(Icd {
                    group: "shared".into(),
                    hits: 3,
                    interval: Time::ms(2500),
                }),
            },
        };
        events.push(event);
    }
    let mut other = events[0].clone();
    other.id = "other".into();
    other.at.time = Time::ms(150);
    other.role = 2;
    events.push(other);
    let battle = encounter(Time::ms(2500));
    let result = battle.replay(&events).unwrap();
    assert!(!result.events.iter().any(|e| e.hit_element().is_some()));
    let applications: Vec<_> = result
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Application { accepted: true, .. }))
        .map(|e| (e.action.as_str(), e.targets[0]))
        .collect();
    assert_eq!(
        applications,
        [
            ("hit0", 0),
            ("hit0", 1),
            ("other", 0),
            ("other", 1),
            ("hit4", 0),
            ("hit5", 1),
            ("hit6", 0),
            ("hit6", 1),
        ]
    );
    events.reverse();
    assert_eq!(result, battle.replay(&events).unwrap());
}

fn mona(id: &str, ms: u64, timing: BubbleTiming) -> Action {
    let mut event = hit(id, ms, 0, Element::Hydro, 1.0);
    event.at.root = 0;
    event.kind = ActionKind::MonaBurst { talent: 10, timing };
    event
}

#[test]
fn natural_thaw_precedes_equal_time_hits_and_pops_each_automatic_bubble_once() {
    let battle = encounter(Time::frames(617));
    let mut events = vec![
        mona("burst", 0, BubbleTiming::Automatic),
        hit("ice", 100, 1, Element::Cryo, 2.0),
    ];
    for tick in [120, 315, 316, 317, 615, 616, 617] {
        let mut check = hit(&format!("probe{tick}"), 0, 2, Element::Physical, 0.0);
        check.at.time = Time::frames(tick);
        if tick == 120 {
            check.kind = ActionKind::Hit {
                element: Element::Physical,
                impulse: false,
                application: None,
            };
        }
        events.push(check);
    }
    let trace = battle.replay(&events).unwrap();
    let probe = |id: &str| {
        trace
            .events
            .iter()
            .find(|e| e.action == id && e.is_character_hit())
            .unwrap()
    };
    let last = probe("probe315");
    near(last.before[0].resonance_crit, 0.15);
    near(last.before[0].blizzard_crit, 0.4);
    // The residual Cryo was already fading while Frozen shielded it.
    // It expires at 4.6 s, before either of the two relevant probe hits.
    near(probe("probe120").before[1].blizzard_crit, 0.2);
    near(last.before[1].blizzard_crit, 0.0);
    assert_eq!(last.before[1].aura.frozen.amount, 0.0);
    let boundary = probe("probe316");
    let thaw = trace
        .events
        .iter()
        .find(|e| matches!(e.kind, EventKind::Thaw(ThawReason::Natural)))
        .unwrap();
    assert_eq!(thaw.at.time, Time::frames(316));
    assert!(thaw.at < boundary.at);
    near(boundary.before[0].blizzard_crit, 0.0);
    let bubbles: Vec<_> = trace
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::MonaBubble))
        .map(|e| (e.at.time.frame(), e.targets[0]))
        .collect();
    assert_eq!(bubbles, [(316, 1), (317, 0)]);
    near(probe("probe615").before[0].omen_bonus, 0.6);
    near(probe("probe616").before[0].omen_bonus, 0.0);
    assert_eq!(trace.omen[0].end, Time::frames(616));
}

#[test]
fn bubble_delay_replacement_and_exclusive_tail_do_not_reopen_old_casts() {
    let mut battle = encounter(Time::ms(11000));
    let mut events = vec![
        mona("first", 0, BubbleTiming::Automatic),
        mona("second", 500, BubbleTiming::Delay(Time::ms(2000))),
    ];
    events.push(hit("impulse", 3000, 2, Element::Physical, 0.0));
    let trace = battle.replay(&events).unwrap();
    let fire = Time::frames(108) + Time::ms(2500);
    let bubbles: Vec<_> = trace
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::MonaBubble))
        .collect();
    assert_eq!(bubbles.len(), 2);
    assert!(bubbles
        .iter()
        .all(|e| e.action == "second" && e.at.time == fire));
    assert_eq!(trace.omen[0].end, Time::frames(107) + Time::ms(500));
    battle.end = fire;
    battle.end_hit = EndHit::Exclude;
    assert!(!battle
        .replay(&events)
        .unwrap()
        .events
        .iter()
        .any(|e| matches!(e.kind, EventKind::MonaBubble)));
    battle.end_hit = EndHit::Include;
    assert_eq!(
        battle
            .replay(&events)
            .unwrap()
            .events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::MonaBubble))
            .count(),
        2
    );
}
