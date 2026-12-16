use kuutar_core::special::Rules;
use kuutar_core::timeline::{amplification, options, Element::*, ManualReaction::*};
use kuutar_core::timeline::{
    Action, ActionKind, Application, Element, Encounter, EndHit, EventKind, ManualAxis, Position,
    Time,
};

#[test]
fn options_and_amplification_use_the_contact_element() {
    assert_eq!(options(Hydro), [Vaporize, ElectroCharged]);
    assert_eq!(options(Physical), []);
    assert_eq!(
        options(Anemo),
        [Swirl(Pyro), Swirl(Hydro), Swirl(Cryo), Swirl(Electro)]
    );
    assert_eq!(
        options(Geo),
        [
            Crystallize(Pyro),
            Crystallize(Hydro),
            Crystallize(Cryo),
            Crystallize(Electro)
        ]
    );
    assert_eq!(amplification(Vaporize, Pyro, 0.0, 0.0), Some(1.5));
    assert_eq!(amplification(Vaporize, Hydro, 0.0, 0.0), Some(2.0));
    assert_eq!(amplification(Melt, Hydro, 0.0, 0.0), None);
    assert_eq!(amplification(Melt, Cryo, 0.0, 0.0), Some(1.5));
    let full = amplification(Melt, Pyro, 1400.0, 0.15).unwrap();
    assert!((full - 5.0777777777777775).abs() < 1e-12);
}

fn axis() -> ManualAxis {
    ManualAxis {
        encounter: Encounter {
            actors: [Pyro, Pyro, Electro, Electro],
            initial_active: 1,
            freezable: vec![true, true],
            blizzard_strayer: [false; 4],
            end: Time::ms(15000),
            end_hit: EndHit::Include,
            special: Rules {
                lunar: false,
                conduct: false,
                swirl: false,
                enhanced: false,
                replace_prism: false,
            },
        },
        actions: Vec::new(),
        selections: Vec::new(),
        chevreuse: Some(0),
        resources: None,
    }
}

fn hit(id: &str, part: &str, ms: u64, element: Element) -> Action {
    Action {
        id: id.to_string(),
        part: part.to_string(),
        role: 2,
        targets: vec![0],
        enabled: true,
        at: Position {
            time: Time::ms(ms),
            root: 10,
            order: 0,
            step: 0,
        },
        kind: ActionKind::Hit {
            element,
            impulse: true,
            application: (element != Physical).then_some(Application {
                gauge: 1.0,
                icd: None,
            }),
        },
    }
}

#[test]
fn segment_choices_follow_each_cast_when_moved_copied_or_round_tripped() {
    let mut a = axis();
    a.actions = vec![
        hit("cast", "one", 100, Pyro),
        hit("cast", "two", 300, Hydro),
    ];
    assert_eq!(
        a.choices("cast", "two").unwrap(),
        [Vaporize, ElectroCharged]
    );
    assert!(a.select("cast", "one", vec![Vaporize, Melt]).is_err());
    assert!(a.select("cast", "two", vec![Superconduct]).is_err());
    assert!(a.select("cast", "two", vec![Swirl(Cryo)]).is_err());
    a.select("cast", "one", vec![Vaporize, Overload]).unwrap();
    a.select("cast", "two", vec![ElectroCharged]).unwrap();
    a.copy_action("cast", "copy").unwrap();
    a.move_action("copy", Time::ms(500), 30).unwrap();
    a.select("copy", "one", vec![Melt]).unwrap();
    a.actions.reverse();
    let encoded = serde_json::to_value(&a).unwrap();
    let mut restored: ManualAxis = serde_json::from_value(encoded.clone()).unwrap();
    restored.remove_action("cast").unwrap();
    assert_eq!(restored.actions.len(), 2);
    assert_eq!(restored.selections.len(), 2);
    assert_eq!(restored.actions[0].at.time, Time::ms(700));
    assert_eq!(restored.actions[0].at.root, 30);
    assert!(restored.selections.iter().all(|r| r.action == "copy"));
    assert_eq!(restored.selections[0].reactions, [Melt]);
    assert_eq!(a.selections[0].reactions, [Vaporize, Overload]);
    let mut legacy = encoded;
    legacy.as_object_mut().unwrap().remove("selections");
    assert!(serde_json::from_value::<ManualAxis>(legacy).is_err());
}

#[test]
fn background_overload_notifies_chevreuse_once_and_expires_at_six_seconds() {
    use kuutar_core::timeline::ManualEffect;
    let mut a = axis();
    let mut change = hit("swap", "switch", 99, Physical);
    change.kind = ActionKind::Switch;
    change.targets.clear();
    change.role = 3;
    let mut after = hit("after", "a", 100, Pyro);
    after.at.order = 1;
    after.targets.push(1);
    let mut missed = hit("miss", "hit", 200, Electro);
    missed.enabled = false;
    a.actions = vec![
        change,
        hit("off", "hit", 100, Electro),
        after,
        missed,
        hit("last", "a", 6099, Pyro),
        hit("late", "a", 6100, Electro),
    ];
    for id in ["off", "miss"] {
        a.select(id, "hit", vec![Overload]).unwrap();
    }
    let result = a.replay().unwrap();
    let reactions: Vec<_> = result
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Manual { .. }))
        .collect();
    assert_eq!(reactions.len(), 1);
    let e = reactions[0];
    assert_eq!(
        (e.role, e.active, e.action.as_str(), e.part.as_str()),
        (2, 3, "off", "hit")
    );
    assert_eq!(e.targets, [0]);
    assert_eq!(
        e.kind,
        EventKind::Manual {
            reaction: Overload,
            effect: ManualEffect::Chevreuse {
                source: 0,
                until: Time::ms(6100)
            }
        }
    );
    let read = |id: &str, target: usize| {
        result
            .events
            .iter()
            .find(|e| e.action == id && e.is_character_hit())
            .unwrap()
            .before[target]
            .pyro_electro_res_minus
    };
    assert_eq!(read("off", 0), 0.0);
    assert_eq!(read("after", 0), 0.4);
    assert_eq!(read("after", 1), 0.0);
    assert_eq!(read("last", 0), 0.4);
    assert_eq!(read("late", 0), 0.0);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| e.hit_element().is_some())
            .count(),
        4
    );
    a.encounter.actors[1] = Hydro;
    assert!(a
        .replay()
        .unwrap()
        .events
        .iter()
        .flat_map(|e| &e.before)
        .all(|s| s.pyro_electro_res_minus == 0.0));
}

#[test]
fn automatic_override_is_local_to_the_same_hit_target_and_element() {
    use kuutar_core::timeline::ManualEffect;
    for (aura, trigger, ordinary, other) in [
        (Cryo, Electro, Superconduct, ElectroCharged),
        (Cryo, Anemo, Swirl(Cryo), Swirl(Pyro)),
        (Hydro, Geo, Crystallize(Hydro), Crystallize(Electro)),
    ] {
        let mut a = axis();
        a.chevreuse = None;
        a.encounter.actors = [aura, Hydro, trigger, Cryo];
        a.encounter.end = Time::ms(110);
        a.encounter.special.conduct = trigger == Electro;
        a.encounter.special.swirl = trigger == Anemo;
        a.encounter.special.lunar = trigger == Geo;
        let mut seed = hit("seed", "one", 0, aura);
        seed.role = 0;
        let mut both = hit("multi", "one", 100, trigger);
        both.targets.push(1);
        a.actions = vec![seed, both, hit("multi", "two", 105, trigger)];
        let untouched = a.replay().unwrap();
        a.select("multi", "one", vec![ordinary, other]).unwrap();
        a.select("multi", "two", vec![other]).unwrap();
        let trace = a.replay().unwrap();
        assert_eq!(trace.targets, untouched.targets);
        assert_eq!(trace.special, untouched.special);
        assert_eq!(trace.priority.len(), 1);
        assert_eq!(trace.priority[0].target, 0);
        assert_eq!(trace.priority[0].selected, ordinary);
        let actual: Vec<_> = trace
            .events
            .iter()
            .filter_map(|e| {
                if let EventKind::Manual { reaction, effect } = e.kind {
                    if let Crystallize(color) = reaction {
                        assert_eq!(effect, ManualEffect::Pickup(color));
                    }
                    Some((e.part.as_str(), e.targets[0], reaction))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            actual,
            [
                ("one", 1, ordinary),
                ("one", 0, other),
                ("one", 1, other),
                ("two", 0, other)
            ]
        );
        assert_eq!(
            trace
                .events
                .iter()
                .filter(|e| e.hit_element().is_some())
                .count(),
            3
        );
    }
}

#[test]
fn ordinary_choices_leave_freezing_and_natural_thaw_unchanged() {
    let mut a = axis();
    a.actions = vec![
        hit("water", "h", 0, Hydro),
        hit("ice", "i", 100, Cryo),
        hit("heat", "p", 200, Pyro),
    ];
    let none = a.replay().unwrap();
    a.select("water", "h", vec![ElectroCharged]).unwrap();
    a.select("ice", "i", vec![Melt]).unwrap();
    a.select("heat", "p", vec![Burning, Vaporize, Overload])
        .unwrap();
    let selected = a.replay().unwrap();
    assert_eq!(selected.targets, none.targets);
    let automatic = |r: &kuutar_core::timeline::Replay| {
        r.events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Frozen | EventKind::Thaw(_)))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(automatic(&none).len(), 2);
    assert_eq!(automatic(&selected), automatic(&none));
    assert_eq!(
        selected
            .events
            .iter()
            .filter(|e| e.is_character_hit())
            .count(),
        3
    );
    assert_eq!(
        selected
            .events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Manual { .. }))
            .count(),
        5
    );
}

#[test]
fn superconduct_ends_at_twelve_seconds_only_on_the_selected_target() {
    let mut a = axis();
    let mut last = hit("last", "a", 11999, Physical);
    last.targets.push(1);
    a.actions = vec![
        hit("ice", "a", 0, Cryo),
        last,
        hit("late", "a", 12000, Physical),
    ];
    a.select("ice", "a", vec![Superconduct]).unwrap();
    let trace = a.replay().unwrap();
    let physical: Vec<_> = trace
        .events
        .iter()
        .filter(|e| e.hit_element() == Some(Physical))
        .flat_map(|e| e.before.iter().map(|s| s.physical_res_minus))
        .collect();
    assert_eq!(physical, [0.4, 0.0, 0.0]);
}

#[test]
fn candidate_gates_replay_the_buff_and_only_the_selected_damage_is_amplified() {
    use kuutar_core::timeline::{Candidate, Gate, HitInput};
    let mut a = axis();
    a.actions = vec![
        hit("strike", "proc", 100, Electro),
        hit("spell", "first", 200, Pyro),
        hit("spell", "second", 250, Pyro),
    ];
    a.select("strike", "proc", vec![Overload]).unwrap();
    a.select("spell", "first", vec![Vaporize]).unwrap();
    let trace = a.replay().unwrap();
    let hits: Vec<_> = trace
        .events
        .iter()
        .filter(|e| e.is_character_hit())
        .map(|e| HitInput {
            event_id: e.id.clone(),
            target: 0,
            before_resistance: 1000.0,
            resistance: 0.1,
            mastery: 0.0,
            bonus: 0.0,
        })
        .collect();
    let direct = trace.score(&hits).unwrap();
    assert_eq!(
        direct
            .hits
            .iter()
            .map(|h| h.amplification)
            .collect::<Vec<_>>(),
        [1.0, 1.5, 1.0]
    );
    assert!((direct.expectation - 3775.0).abs() < 1e-9);
    let live = Candidate {
        gates: vec![],
        hits: hits.clone(),
        special_hits: None,
    };
    let missed = Candidate {
        gates: vec![Gate {
            action: "strike".into(),
            part: "proc".into(),
            enabled: false,
        }],
        hits: hits[1..].to_vec(),
        special_hits: None,
    };
    let batch = a.score_batch(&[live.clone(), missed, live]).unwrap();
    assert_eq!(batch[0], direct);
    assert_eq!(batch[2], direct);
    assert!((batch[1].expectation - 2250.0).abs() < 1e-9);
    assert!(trace
        .score(&hits[1..])
        .unwrap_err()
        .contains(&hits[0].event_id));
    let mut stale = hits.clone();
    stale.push(HitInput {
        target: 1,
        ..hits[1].clone()
    });
    assert!(trace.score(&stale).unwrap_err().contains(&hits[1].event_id));
}

#[test]
fn public_example_selects_the_bubble_damage_not_the_initial_water() {
    use kuutar_core::execute_json;
    use serde_json::{json, Value};
    let sample = include_str!("../examples/rotation.json");
    let request: Value = serde_json::from_str(sample).unwrap();
    let replay = execute_json(sample).unwrap();
    let events = replay["events"].as_array().unwrap();
    let bubble = events
        .iter()
        .find(|event| event["kind"] == "MonaBubble")
        .unwrap();
    assert_eq!(bubble["at"]["time"], 317 * 50);
    let manual: Vec<_> = events
        .iter()
        .filter(|event| event["kind"].get("Manual").is_some())
        .collect();
    assert_eq!(manual.len(), 1);
    assert_eq!(manual[0]["parent"], bubble["id"]);
    assert_eq!(
        manual[0]["kind"]["Manual"],
        json!({"reaction":"Vaporize","effect":"Amplify"})
    );

    let query = json!({"operation":"reaction_options","axis":request["axis"],"action":"mq","part":"bubble"});
    assert_eq!(
        execute_json(&query.to_string()).unwrap(),
        json!(["Vaporize", "ElectroCharged"])
    );
    let hits: Vec<_> = events
        .iter()
        .filter(|e| !e["before"].as_array().unwrap().is_empty())
        .map(|event| {
            json!({"event_id":event["id"],"target":0,"before_resistance":1000,
            "resistance":0.1,"mastery":0,"bonus":0})
        })
        .collect();
    assert_eq!(hits.len(), 2);
    let batch = json!({"operation":"score_batch","axis": request["axis"],
        "candidates":[{"gates":[],"hits":hits}]});
    let scored = execute_json(&batch.to_string()).unwrap();
    assert_eq!(
        scored[0]["character_damage"],
        json!([1800.0, 900.0, 0.0, 0.0])
    );
    assert_eq!(scored[0]["expectation"], 2700.0);
}

#[test]
fn a_missing_seed_removes_the_special_hit_and_restores_the_manual_event() {
    use kuutar_core::special::{Modifiers, SpecialKind};
    use kuutar_core::timeline::{Candidate, Gate, HitInput, SpecialInput, SpecialMember};
    let mut a = axis();
    a.chevreuse = None;
    a.encounter.actors = [Cryo, Hydro, Anemo, Pyro];
    a.encounter.special.swirl = true;
    a.encounter.freezable = vec![true];
    a.encounter.end = Time::ms(150);
    let mut seed = hit("ice", "seed", 0, Cryo);
    seed.role = 0;
    a.actions = vec![seed, hit("wind", "swirl", 100, Anemo)];
    a.select("wind", "swirl", vec![Swirl(Cryo), Swirl(Pyro)])
        .unwrap();
    let trace = a.replay().unwrap();
    assert_eq!(trace.priority.len(), 1);
    let hits: Vec<_> = trace
        .events
        .iter()
        .filter(|e| e.is_character_hit())
        .map(|e| HitInput {
            event_id: e.id.clone(),
            target: 0,
            before_resistance: 100.0,
            resistance: 0.0,
            mastery: 0.0,
            bonus: 0.0,
        })
        .collect();
    let special = trace
        .events
        .iter()
        .find_map(|e| match &e.kind {
            EventKind::Special(SpecialKind::Hit(impact)) => Some((e, impact)),
            _ => None,
        })
        .unwrap();
    assert_eq!(special.0.at.time, Time::ms(150));
    let owner = |role: usize, actor_id: &str, resistance: f64| SpecialMember {
        role,
        actor_id: actor_id.to_owned(),
        level: 90,
        defense: 800.0,
        resistance,
        modifiers: Modifiers {
            mastery: 0.0,
            base_bonus: 0.0,
            reaction_bonus: 0.0,
            multiplier: 1.0,
            flat: 0.0,
            elevation: 0.0,
            critical_rate: 0.0,
            critical_damage: 0.0,
        },
    };
    let mut input = SpecialInput {
        event_id: special.0.id.clone(),
        target: 0,
        snapshot: special.1.snapshot,
        members: vec![owner(2, "wind", 0.5), owner(0, "ice", 0.0)],
    };
    let result = trace
        .score_with_special(&hits, std::slice::from_ref(&input))
        .unwrap();
    let base = 1446.8535 * 0.75;
    assert!((result.character_damage[0] - 100.0 - 0.6 * base).abs() < 1e-9);
    assert!((result.character_damage[2] - 100.0 - 0.3 * 0.5 * base).abs() < 1e-9);
    assert_eq!(result.special_hits.len(), 1);
    assert_eq!(result.special_hits[0].contributions.len(), 2);
    let with = Candidate {
        gates: vec![],
        hits: hits.clone(),
        special_hits: Some(vec![input.clone()]),
    };
    let without = Candidate {
        gates: vec![Gate {
            action: "ice".into(),
            part: "seed".into(),
            enabled: false,
        }],
        hits: vec![hits[1].clone()],
        special_hits: None,
    };
    let missed = a.replay_candidate(&without.gates).unwrap();
    assert!(missed.priority.is_empty());
    assert_eq!(
        missed
            .events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Manual { .. }))
            .count(),
        2
    );
    let candidates = [with.clone(), without, with];
    let batch = a.score_batch(&candidates).unwrap();
    assert_eq!(batch[0], result);
    assert_eq!(batch[2], result);
    assert_eq!(batch[1].expectation, 100.0);
    let request = serde_json::json!({"operation":"score_batch","axis":a,"candidates":candidates});
    let decoded = kuutar_core::execute_json(&request.to_string()).unwrap();
    assert_eq!(decoded, serde_json::json!(batch));
    assert!(trace.score(&hits).unwrap_err().contains(&input.event_id));
    input.snapshot.time = special.0.at.time;
    assert!(trace
        .score_with_special(&hits, &[input])
        .unwrap_err()
        .contains("snapshot"));
}
