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

fn with_weapon(role: usize, name: &str, params: Value) -> Value {
    let mut raw: Value = serde_json::from_str(SAMPLE).unwrap();
    let team = &mut raw["team"];
    team["profiles"][role]["weapon"]["name"] = json!(name);
    team["profiles"][role]["weapon"]["params"] = params;
    let inventory: Vec<_> = team["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["artifacts"].as_array().unwrap())
        .collect();
    json!({"operation":"joint_batch","team":team,"inventory":inventory,
        "candidates":[IDS],"detail":true,"verify":true})
}

fn close(actual: &Value, expected: f64) {
    assert!(
        (actual.as_f64().unwrap() - expected).abs() < 1e-10 * expected.abs().max(1.),
        "{actual} != {expected}"
    );
}

#[test]
fn jade_cutter_converts_hp_after_hydro_resonance() {
    let q = with_weapon(0, "PrimordialJadeCutter", json!("NoConfig"));
    let result = run(&json!({"operation":"team_result","team":q["team"]}));
    let p = &result["panels"][0];
    let hp = 12417. * (1. + 0.20 + 0.25) + 4780.;
    let atk = (359. + 542.) * (1. + 3. * 0.466) + 311. + 0.012 * hp;
    close(&p["hp"], hp);
    close(&p["atk"], atk);
}

#[test]
fn royal_spear_healing_paths_match_all_ten_independent_coin_flips() {
    let mut q = with_weapon(2, "RoyalSpear", json!("NoConfig"));
    q["team"]["profiles"][2]["character"]["constellation"] = json!(4);
    q["team"]["rotation"]["characters"][2]["constellation"] = json!(4);
    q["team"]["rotation"]["axis"]["timeline"]
        .as_array_mut()
        .unwrap()
        .truncate(14);
    let result = run(&q);
    let row = &result["rows"][0];
    assert_eq!(row["branches"], 8);
    // Attack at 3.383s precedes Cryo resonance. All six later contacts
    // see Cryo. The 7.5s attack precedes the heal at the same timestamp.
    // Heal rolls observe stacks, and do not consume them.
    let mut expected = [0.; 8];
    for bits in 0..1024 {
        let mut stacks = 0;
        let mut weight = 1.;
        let mut path = 0;
        for t in 0..10 {
            let heal = matches!(t, 4 | 7 | 9);
            let yes = bits & (1 << t) != 0;
            let rate = 0.242 + 0.08 * stacks as f64 + if heal || t == 0 { 0. } else { 0.15 };
            weight *= if yes { rate } else { 1. - rate };
            if heal {
                path = 2 * path + usize::from(yes);
            } else {
                stacks = if yes { 0 } else { (stacks + 1).min(5) };
            }
        }
        expected[path] += weight;
    }
    for path in row["paths"].as_array().unwrap() {
        let rolls = path["report"]["rolls"].as_array().unwrap();
        assert_eq!(rolls.len(), 3);
        let index = rolls
            .iter()
            .fold(0, |bits, r| 2 * bits + usize::from(r["taken"] == true));
        close(&path["weight"], expected[index]);
        expected[index] = 0.;
    }
    assert_eq!(expected, [0.; 8]);
}

#[test]
fn black_sword_recomputes_cooldown_branch_weights_for_each_candidate() {
    let mut request = with_weapon(1, "TheBlackSword", json!("NoConfig"));
    request["team"]["rotation"]["axis"]["timeline"]
        .as_array_mut()
        .unwrap()
        .truncate(5);
    let mut extra = request["inventory"][6].clone();
    extra["id"] = json!(405);
    extra["sub_stats"]
        .as_array_mut()
        .unwrap()
        .push(json!(["CriticalRate", 0.10]));
    request["inventory"].as_array_mut().unwrap().push(extra);
    let mut changed = IDS;
    changed[1][1] = 405;
    request["candidates"] = json!([IDS, changed, IDS]);
    let result = run(&request);
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows[0], rows[2]);
    for (row, bonus) in rows.iter().zip([0., 0.10]) {
        // Furina's two normal contacts share a five-second healing cooldown.
        // A success on hit one suppresses the second trial altogether.
        let p = 0.05 + 0.192 + 0.276 + bonus;
        assert_eq!(row["branches"], 3);
        close(&row["probability_mass"], 1.);
        let mut distinct = Vec::new();
        for path in row["paths"].as_array().unwrap() {
            let heals = path["report"]["heals"].as_array().unwrap();
            let rolls = path["report"]["rolls"].as_array().unwrap();
            let expected = match (rolls.len(), heals.len()) {
                (1, 1) => p,
                (2, 1) => (1. - p) * p,
                (2, 0) => (1. - p) * (1. - p),
                other => panic!("invalid number of trials and procs {other:?}"),
            };
            close(&path["weight"], expected);
            distinct.push((rolls.len(), heals.len()));
        }
        distinct.sort_unstable();
        assert_eq!(distinct, [(1, 1), (2, 0), (2, 1)]);
    }
}

#[test]
fn widsith_keeps_one_theme_for_all_subsequent_reads() {
    let mut request = with_weapon(
        3,
        "TheWidsith",
        json!({"TheWidsith":{"t1_rate":0,"t2_rate":0,"t3_rate":0}}),
    );
    let result = run(&request);
    let row = &result["rows"][0];
    assert_eq!(row["branches"], 3);
    let mut modes = Vec::new();
    for mode in ["t1_rate", "t2_rate", "t3_rate"] {
        request["team"]["widsith_mode"] = json!(["average", "average", "average", mode]);
        let fixed = run(&request);
        let fixed = &fixed["rows"][0];
        assert_eq!(fixed["branches"], 1);
        let path = row["paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["report"]["hits"] == fixed["paths"][0]["report"]["hits"])
            .unwrap();
        close(&path["weight"], 1. / 3.);
        assert_eq!(
            path["report"]["heals"],
            fixed["paths"][0]["report"]["heals"]
        );
        modes.push(fixed["damage"].as_f64().unwrap());
    }
    close(&row["damage"], modes.iter().sum::<f64>() / 3.);
}

#[test]
fn cursed_blade_uses_its_trigger_snapshot_and_physical_bonus_only() {
    let request = with_weapon(0, "CursedBlade", json!({"CursedBlade":{"rate":0}}));
    let result = run(&request);
    let row = &result["rows"][0];
    let hits: Vec<_> = row["paths"][0]["report"]["hits"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|hit| hit["category"] == "equipment")
        .collect();
    assert_eq!(hits.len(), 2);
    let attack = (359. + 510.) * (1. + 0.413 + 0.15 + 3. * 0.466) + 311.;
    let normal = 1.80 * attack * 190. / 390. * 0.9;
    for (hit, ms) in hits.iter().zip([7750, 16000]) {
        assert_eq!(hit["action"], "CursedBlade");
        assert_eq!(hit["snapshot"]["time"], 3 * ms);
        assert_eq!(hit["at"]["time"], 3 * ms + 50);
        close(&hit["damage"]["non_critical"], normal);
        close(&hit["damage"]["expectation"], normal * (1. + 0.2 * 0.884));
    }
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
