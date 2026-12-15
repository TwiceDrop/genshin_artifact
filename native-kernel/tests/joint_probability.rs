use mona_native::{
    execute_json,
    team::{evaluate, Team},
};
use serde_json::{json, Value};
use std::collections::HashSet;

const SONG: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json");
const BEACON: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-stellar-beacon-input.json");
const IDS: [[u64; 5]; 4] = [
    [1, 2, 3, 4, 5],
    [101, 102, 103, 104, 105],
    [201, 202, 203, 204, 205],
    [301, 302, 303, 304, 305],
];

fn request(raw: &str, role: usize, co: u8, actions: usize) -> Value {
    let mut event: Value = serde_json::from_str(raw).unwrap();
    let team = &mut event["team"];
    team["profiles"][role]["character"]["constellation"] = json!(co);
    team["rotation"]["characters"][role]["constellation"] = json!(co);
    team["rotation"]["axis"]["timeline"]
        .as_array_mut()
        .unwrap()
        .truncate(actions);
    let inventory: Vec<_> = team["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["artifacts"].as_array().unwrap())
        .collect();
    json!({"operation":"joint_batch","team":team,"inventory":inventory,"candidates":[IDS],"verify":true})
}

fn close(actual: &Value, want: f64) {
    assert!(
        (actual.as_f64().unwrap() - want).abs() <= 1e-10 * want.abs().max(1.),
        "{actual} != {want}"
    );
}

// Deliberately enumerate all bit strings, including unused suffixes. The
// latter automatically marginalize decisions which did not occur.
fn compare(team: &Team, row: &Value, n: u32, p: f64) -> usize {
    let mut total = 0.;
    let mut subtotal = [0.; 4];
    let mut seen = HashSet::new();
    for mask in 0..(1u32 << n) {
        let bits: Vec<_> = (0..n).map(|i| mask & (1 << i) != 0).collect();
        let result = evaluate(team, &bits).unwrap();
        assert!(result.rolls.len() <= n as usize);
        for roll in &result.rolls {
            assert!((roll.probability - p).abs() < 1e-12);
        }
        seen.insert(result.rolls.iter().map(|r| r.taken).collect::<Vec<_>>());
        let ones = mask.count_ones();
        let weight = p.powi(ones as i32) * (1. - p).powi((n - ones) as i32);
        total += result.damage * weight;
        for (i, v) in subtotal.iter_mut().enumerate() {
            *v += result.contributions[i] * weight;
        }
    }
    close(&row["probability_mass"], 1.);
    close(&row["damage"], total);
    for (i, v) in subtotal.into_iter().enumerate() {
        close(&row["contributions"][i], v);
    }
    assert_eq!(row["branches"], seen.len());
    seen.len()
}

#[test]
fn escoffier_rebuilds_critical_healing_probabilities_for_each_hat_and_reuses_no_health_state() {
    let mut request = request(SONG, 2, 4, 14);
    request["detail"] = json!(true);
    let mut hat = request["inventory"][14].clone();
    let mut other = IDS;
    other[2][4] = 405;
    hat["id"] = json!(405);
    hat["main_stat"] = json!(["CriticalRate", 0.311]);
    request["inventory"]
        .as_array_mut()
        .unwrap()
        .push(hat.clone());
    let mut capped = other;
    capped[2][4] = 505;
    let mut always = hat.clone();
    always["id"] = json!(505);
    always["main_stat"] = json!(["CriticalRate", 1.]);
    request["inventory"]
        .as_array_mut()
        .unwrap()
        .push(always.clone());
    request["candidates"] = json!([IDS, other, capped, IDS]);
    let result = execute_json(&request.to_string()).unwrap();
    assert_eq!(result["verified"], 4);
    let rows = &result["rows"];
    assert_eq!(rows[0], rows[3]);
    let mut team: Team = serde_json::from_value(request["team"].clone()).unwrap();
    assert_eq!(compare(&team, &rows[0], 3, 0.242), 8);
    team.profiles[2].artifacts[4] = serde_json::from_value(hat).unwrap();
    assert_eq!(compare(&team, &rows[1], 3, 0.553), 8);
    team.profiles[2].artifacts[4] = serde_json::from_value(always).unwrap();
    assert_eq!(compare(&team, &rows[2], 0, 1.), 1);
    assert_ne!(
        rows[0]["paths"][0]["report"]["heals"],
        rows[1]["paths"][0]["report"]["heals"]
    );
    assert_ne!(rows[0]["damage"], rows[1]["damage"]);
}

#[test]
fn mitya_refunds_unlock_live_contacts_and_are_weighted_once_per_pulse() {
    let request = request(BEACON, 0, 6, 10);
    let team: Team = serde_json::from_value(request["team"].clone()).unwrap();
    let no = evaluate(&team, &[]).unwrap();
    let yes = evaluate(&team, &[true; 10]).unwrap();
    assert_eq!((no.rolls.len(), yes.rolls.len()), (5, 6));
    assert_eq!((no.hits.len(), yes.hits.len()), (38, 39));
    let result = execute_json(&request.to_string()).unwrap();
    let paths = compare(&team, &result["rows"][0], yes.rolls.len() as u32, 0.34);
    assert_eq!(paths, 63);
    let none = 0.66f64.powi(5);
    close(
        &result["rows"][0]["damage"],
        none * no.damage + (1. - none) * yes.damage,
    );
}

#[test]
fn furina_hp_changes_the_number_of_singer_ticks_before_the_cutoff() {
    let mut q = request(SONG, 1, 2, 5);
    let timeline = q["team"]["rotation"]["axis"]["timeline"]
        .as_array_mut()
        .unwrap();
    timeline[2]["action"] = json!("charged");
    timeline.push(json!({"id":"end-at","kind":"switch","timeMs":5350,"actor":"support"}));
    let mut sands = q["inventory"][7].clone();
    sands["id"] = json!(403);
    sands["main_stat"] = json!(["HPPercentage", 0.466]);
    q["inventory"].as_array_mut().unwrap().push(sands);
    let mut hp = IDS;
    hp[1][2] = 403;
    q["candidates"] = json!([IDS, hp, IDS]);
    q["detail"] = json!(true);
    let response = execute_json(&q.to_string()).unwrap();
    let rows = &response["rows"];
    assert_eq!(rows[0], rows[2]);
    let times = |i: usize| {
        rows[i]["paths"][0]["report"]["heals"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|h| h["healing"] == "furina_singer")
            .map(|h| h["at"]["time"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    // Charged at 2.5 s, first heal 63 frames later. 105 frames from the
    // higher-HP build fit before 5.35 s, 109 frames from the other do not.
    let first = 2500 * 3 + 63 * 50;
    assert_eq!(times(0), [first]);
    assert_eq!(times(1), [first, first + 105 * 50]);
    assert_eq!(rows[1]["duration"], 5.35);
}
