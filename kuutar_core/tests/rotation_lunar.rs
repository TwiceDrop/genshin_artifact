use kuutar_core::rotation::{Axis, Character, Rotation};
use kuutar_core::special::{ImpactKind, SpecialKind};
use kuutar_core::timeline::{EventKind, Time};
use serde_json::{json, Value};

fn rotation(ms: u64) -> Rotation {
    let mut axis: Axis = serde_json::from_str(include_str!(
        "../../examples/team-dps/zibai-lunar-crystallize.json"
    ))
    .unwrap();
    axis.timeline
        .iter_mut()
        .find(|r| r.id == "normal-2-4")
        .unwrap()
        .time_ms = ms as f64;
    let characters = std::array::from_fn(|i| Character {
        name: axis.members[i].character.clone(),
        level: 90,
        ascend: false,
        constellation: [1, 0, 0, 6][i],
        skill1: 9,
        skill2: [9, 9, 9, 12][i],
        skill3: [9, 9, 9, 12][i],
        params: json!({}),
        resonated_elements: vec![],
    });
    Rotation {
        axis,
        characters,
        freezable: vec![true],
        blizzard_strayer: [false; 4],
        selections: vec![],
    }
}

#[test]
fn one_edited_command_moves_the_last_harmony_inside_the_axis() {
    let references: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/team-events.json"
    ))
    .unwrap();
    for (name, ms, count, last, impacts) in [
        ("lunar", 16400, 15, 61300, 12),
        ("early", 16300, 17, 56799, 15),
    ] {
        let input = rotation(ms);
        let result = input.compile().unwrap();
        assert_eq!(result.end, Time::ms(20500));
        let events = &result.replay.events;
        let hits: Vec<_> = events.iter().filter(|e| e.is_character_hit()).collect();
        assert_eq!(hits.len(), 69);
        for (hit, refrow) in hits
            .iter()
            .zip(references[name]["contacts"].as_array().unwrap())
        {
            let segment = result.segment(hit).unwrap();
            let old = refrow["id"].as_str().unwrap();
            assert_eq!(
                hit.at.time.ticks(),
                refrow["tick"].as_u64().unwrap(),
                "{old}"
            );
            assert_eq!(hit.role, refrow["role"].as_u64().unwrap() as usize, "{old}");
            assert_eq!(
                hit.at.root,
                refrow["root"].as_i64().unwrap() as i32,
                "{old}"
            );
            assert_eq!(json!(segment.element), refrow["element"], "{old}");
            assert_eq!(json!(segment.model), refrow["model"], "{old}");
            assert_eq!(segment.at, hit.at);
            if old.contains("illuga-c2") {
                assert!(hit.part.contains("illuga-c2"));
                assert_eq!(segment.index, 11);
            } else {
                assert_eq!(format!("{}/{}", hit.action, hit.part), old);
            }
        }
        let contacts = events
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    EventKind::Special(SpecialKind::LunarCrystallize { .. })
                )
            })
            .count();
        assert_eq!(contacts, count);
        let harmony: Vec<_> = events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Special(SpecialKind::Harmony { .. })))
            .map(|e| e.at.time.ticks())
            .collect();
        assert_eq!(harmony, [16500, 27000, 38100, ms * 3, last]);
        let landed: Vec<_> = events
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Special(SpecialKind::Hit(hit)) if hit.kind == ImpactKind::Harmony => {
                    Some((hit, e.at.time))
                }
                _ => None,
            })
            .collect();
        assert_eq!(landed.len(), impacts);
        for (hit, at) in landed {
            assert!(hit.domain_double);
            assert_eq!(at - hit.snapshot.time, Time::frames(10));
            assert!(result.covered("月之领域", hit.snapshot));
            assert!(result.covered("露米", hit.snapshot));
            assert!(result.covered("夜莺之歌", hit.snapshot));
        }
        let costs: Vec<_> = result
            .resources
            .iter()
            .filter(|r| r.resource == "时隙浮光")
            .map(|r| (r.before, r.after))
            .collect();
        assert_eq!(
            costs,
            [
                (100., 30.),
                (90., 20.),
                (100., 30.),
                (100., 30.),
                (100., 30.)
            ]
        );
        let stride = result
            .segments
            .iter()
            .find(|s| s.index == 15 && s.role == 0)
            .unwrap();
        assert_eq!(stride.config["Zibai"]["c1_rate"], 1);
        assert_eq!(result, input.compile().unwrap());
    }
}

#[test]
fn constellation_branch_moves_the_cast_and_unavailable_strides_do_not_hit() {
    let mut input = rotation(16400);
    input.characters[0].constellation = 0;
    let other = input.compile().unwrap();
    assert_eq!(other.end, Time::ms(20000));
    assert!(!other.segments.iter().any(|s| s.action == "initial-stride"));
    assert_eq!(
        other
            .segments
            .iter()
            .find(|s| s.role == 0 && s.index == 16)
            .unwrap()
            .at
            .time,
        Time::ms(8500)
    );
    let cold = json!([
        {"id":"stance","kind":"action","actor":"member1","action":"skill","timeMs":100},
        {"id":"too-early","kind":"action","actor":"member1","action":"stride","timeMs":200},
        {"id":"charged","kind":"action","actor":"member1","action":"stride","timeMs":7100}
    ]);
    input.axis.timeline = serde_json::from_value(cold).unwrap();
    let live = input.compile().unwrap();
    assert_eq!(live.segments.len(), 2);
    assert_eq!(live.resources.len(), 2);
    assert!(!live.resources[0].enabled);
    assert_eq!(live.resources[0].before, 1.0);
    assert_eq!(live.resources[1].before, 70.0);
    assert_eq!(live.resources[1].after, 0.0);
    assert_eq!(live.segments[0].at.time, Time::ms(7600));
    assert_eq!(live.end, Time::ms(7100) + Time::frames(34));
    assert_eq!(live.active_at(live.segments[0].at), 0);
    input.axis.end_hit = kuutar_core::timeline::EndHit::Exclude;
    let clipped = input.compile().unwrap();
    assert_eq!(clipped.segments.len(), 1);
    assert_eq!(clipped.resources, live.resources);
}

#[test]
fn repeated_candidate_runs_keep_catalogue_layers_local() {
    let mut input = rotation(16400);
    input.characters[2].constellation = 6;
    let first = input.compile().unwrap();
    assert!(first
        .segments
        .iter()
        .flat_map(|s| &s.catalog_ratio)
        .any(|v| *v > 0.0));
    assert!(first.replay.events.iter().any(|e| matches!(&e.kind,
        EventKind::Special(SpecialKind::Hit(hit)) if hit.catalog.is_some())));
    input.characters[2].constellation = 0;
    let next = input.compile().unwrap();
    assert!(next.segments.iter().all(|s| s.catalog_ratio.is_empty()));
    input.characters[2].constellation = 6;
    assert_eq!(first, input.compile().unwrap());
}

#[test]
fn registry_and_command_errors_are_resolved_at_the_boundary() {
    let mut input = rotation(16400);
    let registry = kuutar_core::rotation::catalog();
    assert_eq!(registry.len(), 24);
    assert_eq!(
        registry
            .values()
            .map(|entry| entry.actions.len())
            .sum::<usize>(),
        262
    );
    input.axis.timeline[0].action = Some("normal.4".into());
    assert!(input.compile().unwrap_err().contains("Columbina/normal.4"));
    input.axis.timeline[0].action = Some("skill".into());
    input.axis.timeline[0].params = Some([("holdMs".into(), 1000.0)].into());
    assert!(input.compile().unwrap_err().contains("params.holdMs"));
}
