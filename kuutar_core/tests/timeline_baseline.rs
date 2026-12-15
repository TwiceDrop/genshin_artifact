//! The JS reference runner produces this file. No JS or WASM runs in Rust tests.
use kuutar_core::special::{ImpactKind, Rules, SpecialKind};
use kuutar_core::timeline::{
    Action, ActionKind, Application, BubbleTiming, Element, Encounter, EndHit, EventKind, Icd,
    Position, Replay, Time,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

const SAVED: &str = include_str!("../../docs/specs/native-rust-kernel/baseline/team-events.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    id: String,
    tick: Time,
    role: usize,
    targets: Vec<usize>,
    root: i32,
    order: i32,
    step: u32,
    kind: String,
    element: Element,
    gauge: Option<f64>,
    group: Option<String>,
    hits: Option<u32>,
    interval: Option<Time>,
    no_impulse: Option<bool>,
}

fn contact(row: Input) -> Action {
    let (id, part) = row.id.split_once('/').unwrap();
    let mut at = Position {
        time: row.tick,
        root: row.root,
        order: row.order,
        step: row.step,
    };
    let kind = if row.kind == "application" {
        // Start from the burst command itself, not the recorded application.
        assert_eq!(id, "mq");
        at = Position {
            time: Time::ms(0),
            root: 0,
            order: 0,
            step: 0,
        };
        ActionKind::MonaBurst {
            talent: 10,
            timing: BubbleTiming::Automatic,
        }
    } else {
        assert_eq!(row.kind, "hit");
        ActionKind::Hit {
            element: row.element,
            impulse: !row.no_impulse.unwrap_or(false),
            application: row.gauge.map(|gauge| Application {
                gauge,
                icd: row.group.map(|group| Icd {
                    group,
                    hits: row.hits.unwrap(),
                    interval: row.interval.unwrap(),
                }),
            }),
        }
    };
    // Several legacy multi-hit normals share eventId, with distinct order.
    Action {
        id: id.into(),
        part: format!("{part}/{}", at.order),
        at,
        role: row.role,
        targets: row.targets,
        enabled: true,
        kind,
    }
}

fn replay(name: &str, reference: &Value) -> Replay {
    use Element::*;
    let lunar = matches!(name, "lunar" | "early");
    let encounter = Encounter {
        actors: match name {
            "freeze" | "retiredShatter" | "mona" => [Hydro, Cryo, Cryo, Cryo],
            "conduct" => [Cryo, Cryo, Electro, Cryo],
            "manualConduct" => [Cryo, Cryo, Electro, Hydro],
            "swirl" => [Anemo, Hydro, Cryo, Anemo],
            "lunar" | "early" => [Geo, Hydro, Geo, Geo],
            _ => panic!("unknown case {name}"),
        },
        initial_active: usize::from(lunar),
        freezable: vec![true; reference["enemyCount"].as_u64().unwrap() as usize],
        blizzard_strayer: [false; 4],
        end: serde_json::from_value(reference["end"].clone()).unwrap(),
        end_hit: EndHit::Include,
        special: Rules {
            lunar,
            conduct: matches!(name, "conduct" | "swirl"),
            swirl: name == "swirl",
            enhanced: false,
            replace_prism: false,
        },
    };
    let input: Vec<Input> = serde_json::from_value(reference["contacts"].clone()).unwrap();
    let actions: Vec<_> = input.into_iter().map(contact).collect();
    let result = encounter.replay(&actions).unwrap();
    assert_eq!(result, encounter.replay(&actions).unwrap());
    let mut observed = HashSet::new();
    for event in &result.events {
        if let Some(parent) = &event.parent {
            assert!(
                observed.contains(parent),
                "{name}: missing parent {parent} of {}",
                event.id
            );
        }
        assert!(
            observed.insert(event.id.clone()),
            "{name}: duplicate {}",
            event.id
        );
    }
    result
}

#[test]
fn restored_reactions_owners_impact_targets_and_snapshots_match_the_recordings() {
    let cases: Value = serde_json::from_str(SAVED).unwrap();
    for name in ["freeze", "mona", "conduct", "swirl", "lunar", "early"] {
        let reference = &cases[name];
        let trace = replay(name, reference);
        let mut reactions = vec![];
        let mut derived = vec![];
        let mut harmony = vec![];
        for e in &trace.events {
            let mut label = None;
            match &e.kind {
                EventKind::Frozen => label = Some("Frozen"),
                EventKind::Special(SpecialKind::StellarConduct) => label = Some("StellarConduct"),
                EventKind::Special(SpecialKind::LunarCrystallize {..}) => label = Some("LunarCrystallize"),
                EventKind::Special(SpecialKind::StellarSwirl {..}) => label = Some("StellarSwirl"),
                EventKind::Special(SpecialKind::Harmony {..}) => harmony.push(e.at.time),
                EventKind::MonaBubble => derived.push(json!({
                    "tick":e.at.time, "role":e.role, "targets":e.targets, "element":e.hit_element(), "type":"MonaBubble",
                })),
                EventKind::Special(SpecialKind::Hit(hit)) => {
                    let mut row = json!({
                        "tick":e.at.time, "role":e.role, "targets":e.targets, "element":e.hit_element(),
                        "roles":hit.contributors, "type":"reaction.stellarSwirl",
                    });
                    if hit.kind == ImpactKind::Harmony {
                        row["type"] = json!("reaction.lunarCrystallize");
                        row["launch"] = json!(hit.snapshot.time);
                        let launch = trace.events.iter().find(|l| Some(&l.id) == e.parent.as_ref()).unwrap();
                        let source = trace.events.iter().find(|s| Some(&s.id) == launch.parent.as_ref()).unwrap();
                        row["harmony"] = json!(source.at.time);
                    }
                    derived.push(row);
                }
                _ => {}
            }
            if let Some(kind) = label {
                reactions.push(json!({
                    "tick":e.at.time, "step":e.at.step, "role":e.role, "targets":e.targets,
                    "type":kind, "trigger":format!("member{}",e.role+1),
                }));
            }
        }
        let omen: Vec<_> = trace
            .omen
            .iter()
            .map(|w| json!({"start":w.start,"end":w.end,"target":w.target}))
            .collect();
        assert_eq!(json!(reactions), reference["reactions"], "{name} reactions");
        assert_eq!(json!(derived), reference["derived"], "{name} impacts");
        assert_eq!(json!(harmony), reference["harmony"], "{name} harmonies");
        assert_eq!(json!(omen), reference["omen"], "{name} Omen windows");
    }
}

#[test]
fn retired_shatter_and_unselected_superconduct_are_not_automatic() {
    let cases: Value = serde_json::from_str(SAVED).unwrap();
    for name in ["retiredShatter", "manualConduct"] {
        let trace = replay(name, &cases[name]);
        assert!(cases[name]["derived"].as_array().unwrap().len() >= 2);
        assert!(trace
            .events
            .iter()
            .filter(|e| e.hit_element().is_some())
            .all(|e| e.is_character_hit()));
        if name == "retiredShatter" {
            assert!(trace.targets.iter().all(|t| t.frozen.amount > 0.0));
        }
    }
}
