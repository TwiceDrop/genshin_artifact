use kuutar_core::team::{evaluate, Report, Team};
use serde_json::Value;

fn request() -> Team {
    let data: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/team-lunar-input.json"
    ))
    .unwrap();
    serde_json::from_value(data["team"].clone()).unwrap()
}

fn close(key: &str, got: f64, want: f64) {
    assert!(
        (got - want).abs() <= 1e-6_f64.max(want.abs() * 1e-9),
        "{key} got {got}, expected {want}"
    );
}

#[test]
fn one_tenth_second_changes_the_last_harmony_and_the_entire_score() {
    let reference: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/team-lunar-scores.json"
    ))
    .unwrap();
    let mut input = request();
    for ms in [16400, 16300] {
        input
            .rotation
            .axis
            .timeline
            .iter_mut()
            .find(|a| a.id == "normal-2-4")
            .unwrap()
            .time_ms = ms as f64;
        let result = evaluate(&input, &[]).unwrap();
        let expected = &reference[ms.to_string()];
        compare(ms, &result, expected);
    }
}

#[test]
fn zero_and_six_constellation_party_rebind_blessings_and_catalogue() {
    let reference: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/team-lunar-extremes.json"
    ))
    .unwrap();
    for c in [0, 6] {
        let mut input = request();
        let expected = &reference[c.to_string()];
        input.rotation.characters = serde_json::from_value(expected["characters"].clone()).unwrap();
        for i in 0..4 {
            input.profiles[i].character = input.rotation.characters[i].clone();
        }
        compare(c, &evaluate(&input, &[]).unwrap(), expected);
    }
}

fn compare(ms: usize, result: &Report, expected: &Value) {
    let mut hits: Vec<_> = expected["hits"].as_array().unwrap().iter().collect();
    assert_eq!(hits.len(), result.hits.len());
    for hit in &result.hits {
        let index = hits
            .iter()
            .position(|h| {
                h[0] == hit.at.time.ticks()
                    && h[1] == hit.role
                    && h[2].as_u64() == hit.index.map(|i| i as u64)
            })
            .unwrap_or_else(|| panic!("unexpected hit {hit:?}"));
        let old = hits.remove(index);
        for (actual, expected) in [
            (hit.damage.expectation, &old[3]),
            (hit.damage.non_critical, &old[4]),
            (hit.damage.critical, &old[5]),
        ] {
            close(
                &format!(
                    "{ms}/{} {}.{} {:?}",
                    hit.at.time.ticks(),
                    hit.action,
                    hit.part,
                    hit.index
                ),
                actual,
                expected.as_f64().unwrap(),
            );
        }
    }
    close(
        "damage",
        result.damage,
        expected["damage"].as_f64().unwrap(),
    );
    close("dps", result.dps, expected["dps"].as_f64().unwrap());
    for role in 0..4 {
        close(
            "role subtotal",
            result.contributions[role],
            expected["contributions"][role].as_f64().unwrap(),
        );
    }
}

#[test]
fn team_rejects_a_different_owner_and_manually_supplied_skill_bonuses() {
    let mut input = request();
    input.profiles.swap(0, 3);
    let fail = evaluate(&input, &[]).unwrap_err();
    assert!(fail.field.contains("profiles[0]"), "{fail}");
    input.profiles.swap(0, 3);
    input.profiles[1].buffs =
        serde_json::from_value(serde_json::json!([{"name":"ZibaiC2","config":"NoConfig"}]))
            .unwrap();
    let fail = evaluate(&input, &[]).unwrap_err();
    assert!(fail.field.contains("profiles[1].buffs"), "{fail}");
}

#[test]
fn equipment_changes_recompute_support_stats_without_mutating_the_next_evaluation() {
    let original = request();
    let mut alternate = original.clone();
    alternate.profiles[2].artifacts[2].main_stat = ("DEFPercentage".into(), 0.583);
    let a = evaluate(&original, &[]).unwrap();
    let b = evaluate(&alternate, &[]).unwrap();
    let again = evaluate(&original, &[]).unwrap();
    assert!(b.contributions[0] > a.contributions[0]);
    assert!(b.contributions[2] > a.contributions[2]);
    assert_eq!(a.hits.len(), b.hits.len());
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        serde_json::to_value(again).unwrap()
    );
}
