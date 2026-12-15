use kuutar_core::rotation::{Axis, Rotation};
use kuutar_core::timeline::EventKind;
use serde_json::{json, Value};

fn replay(name: &str, body: &str) {
    let saved: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/rotation-events.json"
    ))
    .unwrap();
    for cons in [0, 6] {
        let id = format!("{name}/{cons}");
        let reference = &saved[&id];
        let axis: Axis = serde_json::from_str(body).unwrap();
        let rotation = Rotation {
            axis,
            characters: serde_json::from_value(reference["characters"].clone()).unwrap(),
            freezable: vec![true],
            blizzard_strayer: [false; 4],
            selections: vec![],
        };
        let result = rotation.compile().unwrap();
        assert_eq!(
            result.end.ticks(),
            reference["end"].as_u64().unwrap(),
            "{id} end"
        );
        let contacts: Vec<_> = result
            .replay
            .events
            .iter()
            .filter(|e| e.is_character_hit())
            .map(|event| {
                let s = result
                    .segment(event)
                    .unwrap_or_else(|| panic!("missing segment {id}: {}", event.id));
                assert_eq!(s.at, event.at);
                let app = result.replay.events.iter().find_map(|e| match &e.kind {
                    EventKind::Application { gauge, .. }
                        if e.parent.as_deref() == Some(event.id.as_str()) =>
                    {
                        Some(*gauge)
                    }
                    _ => None,
                });
                json!([
                    event.at.time.ticks(),
                    event.role,
                    s.index,
                    s.element,
                    s.model,
                    app
                ])
            })
            .collect();
        let mut expected = reference["hits"].as_array().unwrap().clone();
        if id == "vesna-odette-burst-20_5s/6" {
            // The old ordinary Hydro swirl at 17.05 s consumed the aura.
            // The manual axis retains it. Cryo at frame 1030 thus freezes
            // and the charged attack at frame 1110 can swirl the frozen aura.
            let events = &result.replay.events;
            assert!(events
                .iter()
                .any(|e| e.at.time.frame() == 1030 && matches!(e.kind, EventKind::Frozen)));
            let swirl = events
                .iter()
                .find(|e| {
                    e.at.time.frame() == 1110
                        && matches!(
                            e.kind,
                            EventKind::Special(
                                kuutar_core::special::SpecialKind::StellarSwirl { .. }
                            )
                        )
                })
                .unwrap();
            let old = expected
                .iter_mut()
                .find(|hit| hit[0] == 57200 && hit[1] == 2 && hit[2] == 25)
                .unwrap();
            old[0] = json!(swirl.at.time.ticks() + 50 * (3 + 5));
            expected.sort_by_key(|h| h[0].as_u64().unwrap());
        }
        for (i, (actual, saved)) in contacts.iter().zip(&expected).enumerate() {
            assert_eq!(
                &actual.as_array().unwrap()[..5],
                &saved.as_array().unwrap()[..5],
                "{id} hit {i} of {} vs {}. Previous {:?}",
                contacts.len(),
                expected.len(),
                i.checked_sub(1).map(|j| &contacts[j])
            );
            if actual[3] != "Physical" {
                assert_eq!(
                    actual[5].as_f64(),
                    saved[5].as_f64(),
                    "{id} hit {i} {actual}"
                );
            }
        }
        assert_eq!(contacts.len(), expected.len(), "{id} hits");
        let heals: Vec<_> = result
            .heals
            .iter()
            .map(|h| json!([h.at.time.ticks(), h.role, h.recipients]))
            .collect();
        assert_eq!(json!(heals), reference["heals"], "{id} heals");
        let drains: Vec<_> = result
            .hp_drains
            .iter()
            .map(|d| json!([d.at.time.ticks(), d.role, d.ratio]))
            .collect();
        assert_eq!(json!(drains), reference["drains"], "{id} drains");
    }
}

macro_rules! example {
    ($test:ident,$file:literal) => {
        #[test]
        fn $test() {
            replay(
                $file,
                include_str!(concat!("../../examples/team-dps/", $file, ".json")),
            )
        }
    };
}

example!(skirk_vodyanitsa, "skirk-actions-prototype");
example!(skirk_mona, "skirk-mona-actions-22s");
example!(sandrone_yae, "sandrone-yae-actions");
example!(sandrone_odette, "sandrone-odette-actions");
example!(mitya, "mitya-c6-full-actions-18_3s");
example!(vesna, "vesna-default-19s");
example!(vesna_odette, "vesna-odette-burst-20_5s");
example!(anastasya, "anastasya-cryo-conduct");

#[test]
fn mitya_refund_reads_only_live_pulses_and_reuses_each_result_across_targets() {
    let saved: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/rotation-events.json"
    ))
    .unwrap();
    let rotation = Rotation {
        axis: serde_json::from_str(include_str!(
            "../../examples/team-dps/mitya-c6-full-actions-18_3s.json"
        ))
        .unwrap(),
        characters: serde_json::from_value(
            saved["mitya-c6-full-actions-18_3s/6"]["characters"].clone(),
        )
        .unwrap(),
        freezable: vec![true, true],
        blizzard_strayer: [false; 4],
        selections: vec![],
    };
    let preview = rotation.compile().unwrap();
    let accepted = rotation.compile_with_refunds(&[true]).unwrap();
    assert!(!preview.rolls.is_empty());
    assert!(preview
        .rolls
        .iter()
        .all(|r| !r.taken && r.probability == 0.34));
    assert!(accepted.rolls[0].taken);
    assert_eq!(accepted.rolls[0].key, preview.rolls[0].key);
    for path in [preview, accepted] {
        let keys: std::collections::HashSet<_> = path.rolls.iter().map(|r| &r.key).collect();
        let contacts: Vec<_> = path
            .segments
            .iter()
            .filter(|s| s.state["mityaKind"] == "gradient")
            .collect();
        assert_eq!(keys.len(), path.rolls.len());
        assert_eq!(contacts.len(), path.rolls.len());
        assert!(contacts.iter().all(|s| s.targets == [0, 1]));
    }
}
