use mona_native::execute_json;
use serde_json::{json, Value};

const SAMPLE: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json");
const IDS: [[u64; 5]; 4] = [
    [1, 2, 3, 4, 5],
    [101, 102, 103, 104, 105],
    [201, 202, 203, 204, 205],
    [301, 302, 303, 304, 305],
];

fn run(body: &Value) -> Value {
    execute_json(&body.to_string()).unwrap()
}
fn rate(hit: &Value) -> f64 {
    let damage = &hit["damage"];
    let normal = damage["non_critical"].as_f64().unwrap();
    (damage["expectation"].as_f64().unwrap() - normal)
        / (damage["critical"].as_f64().unwrap() - normal)
}

#[test]
fn blizzard_reads_each_target_and_current_build_instead_of_manual_overrides() {
    let mut base: Value = serde_json::from_str(SAMPLE).unwrap();
    let team = &mut base["team"];
    team["profiles"][0]["artifact_config"] =
        json!({"config_blizzard_strayer":{"critical_bonus":0.4}});
    team["rotation"]["freezable"] = json!([true, false]);
    let mut inventory: Vec<Value> = team["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["artifacts"].as_array().unwrap())
        .cloned()
        .collect();
    for item in &mut inventory[..3] {
        item["set_name"] = json!("BlizzardStrayer");
    }
    let mut extra = inventory[3].clone();
    extra["id"] = json!(404);
    extra["set_name"] = json!("BlizzardStrayer");
    inventory.push(extra);
    let mut four = IDS;
    four[0][3] = 404;
    let mut request = json!({"operation":"joint_batch","team":team,"inventory":inventory,
        "candidates":[IDS,four,IDS],"detail":true,"verify":true});
    let replay = run(&json!({"operation":"rotation","rotation":team["rotation"]}));
    let mut first = Value::Null;
    for flag in [false, true] {
        request["team"]["rotation"]["blizzard_strayer"][0] = json!(flag);
        let response = run(&request);
        let rows = &response["rows"];
        assert_eq!(rows[0], rows[2]);
        if flag {
            assert_eq!(first, *rows);
        } else {
            first = rows.clone();
        }
        let hits = |i: usize| rows[i]["paths"][0]["report"]["hits"].as_array().unwrap();
        let mut seen = [false; 3];
        for (three, four) in hits(0).iter().zip(hits(1)) {
            if three["role"] != 0 {
                continue;
            }
            let event = replay["replay"]["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| {
                    e["action"] == three["action"]
                        && e["part"] == three["part"]
                        && e["at"] == three["at"]
                        && e["before"].as_array().is_some_and(|v| !v.is_empty())
                })
                .unwrap();
            let target = event["before"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["target"] == three["target"])
                .unwrap();
            let aura = &target["aura"];
            let step = if aura["frozen"]["amount"].as_f64().unwrap() > 0. {
                2
            } else if aura["cryo"]["amount"].as_f64().unwrap() > 0. {
                1
            } else {
                0
            };
            let expected = (rate(three) + 0.2 * step as f64).min(1.);
            assert!(
                (rate(four) - expected).abs() < 1e-10,
                "{} {} {expected} {}",
                three["action"],
                three["part"],
                rate(four)
            );
            seen[step] = true;
        }
        assert!(
            seen[2] && (seen[0] || seen[1]),
            "expected frozen and unfrozen targets {seen:?}"
        );
    }
}
