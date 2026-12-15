use mona_native::{execute_json, execute_json_with_control, SearchControl, SearchProgress};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

const INPUT: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-lunar-input.json");
const SCORES: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-lunar-scores.json");
const EXTREMES: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-lunar-extremes.json");
type Ids = [[u64; 5]; 4];
const CURRENT: Ids = [
    [1, 2, 3, 4, 5],
    [101, 102, 103, 104, 105],
    [201, 202, 203, 204, 205],
    [301, 302, 303, 304, 305],
];

fn run(q: &Value) -> Value {
    execute_json(&q.to_string()).unwrap()
}
fn close(actual: &Value, expected: &Value) {
    let want = expected.as_f64().unwrap();
    assert!(
        (actual.as_f64().unwrap() - want).abs() < 1e-8 * want.abs().max(1.),
        "{actual} != {expected}"
    );
}

fn basic() -> Value {
    let input: Value = serde_json::from_str(INPUT).unwrap();
    let team = &input["team"];
    let inventory: Vec<_> = team["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["artifacts"].as_array().unwrap())
        .collect();
    json!({"operation":"joint","team":team,"inventory":inventory,"limit":6})
}

// Four roles share a catalog. Two roles can exchange their sands or take
// a spare third piece. The other eighteen pieces are fixed.
fn six() -> Value {
    let mut q = basic();
    let mut extra = q["inventory"][2].clone();
    extra["id"] = json!(403);
    extra["main_stat"] = json!(["DEFPercentage", 0.583]);
    q["inventory"].as_array_mut().unwrap().push(extra);
    q["inventory"][7]["main_stat"] = json!(["HPPercentage", 0.466]);
    q["roles"] = json!([{"locked_ids":[1,2,4,5]},{"locked_ids":[101,102,104,105]},
        {"lock_current":true},{"lock_current":true}]);
    q
}

fn selected(q: &Value, ids: &Ids) -> Value {
    let mut team = q["team"].clone();
    for (r, row) in ids.iter().enumerate() {
        team["profiles"][r]["artifacts"] = Value::Array(
            row.iter()
                .map(|&id| {
                    q["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|a| a["id"] == id)
                        .unwrap()
                        .clone()
                })
                .collect(),
        );
    }
    team
}

#[test]
fn every_legal_team_matches_independent_enumeration_and_the_unchanged_baseline() {
    let mut q = six();
    let mut scores = Vec::new();
    for first in [3, 103, 403] {
        for second in [3, 103, 403] {
            if first == second {
                continue;
            }
            let mut ids = CURRENT;
            ids[0][2] = first;
            ids[1][2] = second;
            let result = run(&json!({"operation":"team","team":selected(&q,&ids)}));
            scores.push((ids, result));
        }
    }
    let mut previous = Value::Null;
    for (metric, objective) in [
        ("expectation", "damage"),
        ("critical", "dps"),
        ("non_critical", "damage"),
    ] {
        q["metric"] = json!(metric);
        q["objective"] = json!(objective);
        let value = |r: &Value| {
            let amount = if metric == "expectation" {
                r["damage"].as_f64().unwrap()
            } else {
                r[metric]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_f64().unwrap())
                    .sum()
            };
            if objective == "dps" {
                amount / r["duration"].as_f64().unwrap()
            } else {
                amount
            }
        };
        scores.sort_by(|a, b| value(&b.1).total_cmp(&value(&a.1)).then(a.0.cmp(&b.0)));
        for threads in [1, 3] {
            q["threads"] = json!(threads);
            let r = run(&q);
            assert_eq!(r["complete"], true);
            assert_eq!(r["global_optimum"], true);
            assert_eq!(r["candidates"], 6);
            assert_eq!(r["legal_teams"], 6);
            assert_eq!(r["rechecked"], 6);
            assert_eq!(r["baseline"]["ids"], json!(CURRENT));
            for (rank, (ids, expected)) in scores.iter().enumerate() {
                let row = &r["results"][rank];
                assert_eq!(row["ids"], json!(ids));
                let unique: HashSet<_> = ids.iter().flatten().collect();
                assert_eq!(unique.len(), 20);
                for key in [
                    "damage",
                    "dps",
                    "duration",
                    "contributions",
                    "critical",
                    "non_critical",
                ] {
                    assert_eq!(row[key], expected[key], "{key}");
                }
                assert_eq!(row["value"], value(expected));
                if ids == &CURRENT {
                    assert_eq!(row, &r["baseline"]);
                }
            }
            if threads == 1 {
                previous = r["results"].clone();
            } else {
                assert_eq!(r["results"], previous);
            }
        }
    }
}

#[test]
fn role_filters_locks_and_pre_command_panels_are_enforced_before_ranking() {
    let mut q = six();
    q["roles"][0]["filter"] = json!({"sand_main_stat":["HPPercentage"]});
    q["filter"] = json!({"excluded_ids":[403]});
    let r = run(&q);
    assert_eq!(r["candidates"], 1);
    assert_eq!(r["results"][0]["ids"][0][2], 103);
    assert_eq!(r["results"][0]["ids"][1][2], 3);
    q["filter"] = json!({});
    q["roles"][0]["filter"] = json!({});
    q["roles"][0]["constraint"] = json!({"set_mode":{"Set2":"GladiatorsFinale"}});
    q["inventory"][0]["set_name"] = json!("GladiatorsFinale");
    q["inventory"][20]["set_name"] = json!("GladiatorsFinale");
    let r = run(&q);
    assert_eq!(r["candidates"], 6);
    assert_eq!(r["evaluated"], 2);
    assert_eq!(r["pruned_by_set"], 4);
    assert_eq!(r["covered"], 6);
    assert_eq!(r["results"][0]["ids"][0][2], 403);
    q["roles"][1]["constraint"] = json!({"hp_min":1e9,"crit_damage_min":0.5});
    let r = run(&q);
    assert_eq!(r["complete"], true);
    assert_eq!(r["global_optimum"], false);
    assert_eq!(r["legal_teams"], 0);
    q["roles"][0]["locked_ids"] = json!([1, 2, 3, 4, 5]);
    q["roles"][1]["locked_ids"] = json!([101, 102, 3, 104, 105]);
    let e = execute_json(&q.to_string()).unwrap_err();
    assert!(e.field.contains("roles[1].locked_ids"), "{e}");
}

#[test]
fn count_and_time_budgets_or_cancellation_never_claim_an_unproven_optimum() {
    let mut q = basic();
    q["max_evaluations"] = json!(3);
    q["threads"] = json!(3);
    let partial = run(&q);
    assert_eq!(partial["candidates"], 24u64.pow(5));
    assert_eq!(partial["evaluated"], 3);
    assert_eq!(partial["rechecked"], 3);
    assert_eq!(partial["complete"], false);
    assert_eq!(partial["global_optimum"], false);
    assert_eq!(partial["legal_teams"], Value::Null);
    assert_eq!(partial["search_stop_reason"], "evaluation_limit");
    q["threads"] = json!(1);
    assert_eq!(partial["results"], run(&q)["results"]);
    q["max_evaluations"] = json!(4);
    let short = run(&q);
    for r in 0..4 {
        assert!(short["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["ids"][r] != json!(CURRENT[r])));
    }
    q["time_limit_ms"] = json!(0);
    let timeout = run(&q);
    assert_eq!(timeout["timed_out"], true);
    assert_eq!(timeout["global_optimum"], false);
    q["time_limit_ms"] = json!(60000);
    q["max_evaluations"] = json!(1000);
    let cancel = AtomicBool::new(false);
    let trace = Mutex::new(Vec::<SearchProgress>::new());
    let result = execute_json_with_control(
        &q.to_string(),
        &SearchControl {
            cancelled: &cancel,
            progress: &|p| {
                if p.evaluated >= 2 {
                    cancel.store(true, Ordering::Release);
                }
                trace.lock().unwrap().push(p);
            },
        },
    )
    .unwrap();
    assert_eq!(result["search_stop_reason"], "cancelled");
    assert_eq!(result["rechecked"], 2);
    assert_eq!(result["global_optimum"], false);
    let trace = trace.into_inner().unwrap();
    assert!(trace
        .windows(2)
        .all(|pair| pair[0].covered <= pair[1].covered));
    assert!(trace.last().unwrap().cancelled);
}

#[test]
fn saved_id_lists_prefer_current_items_and_missing_presets_leave_the_search_usable() {
    let mut q = six();
    let mut saved = CURRENT;
    saved[0][2] = 403;
    q["initial_ids"] = json!(saved);
    q["minimum_artifact_level"] = json!(20);
    q["max_evaluations"] = json!(1);
    let first = run(&q);
    assert_eq!(first["baseline"]["ids"], json!(saved));
    assert_eq!(first["results"][0]["ids"], json!(saved));
    for missing in [
        Value::Null,
        json!([]),
        json!([999, 998, 997, 996, 995]),
        json!([-1, -1, -1, -1, -1]),
        json!([1, 2, null, 4, 5]),
    ] {
        q["initial_ids"][0] = missing;
        let r = run(&q);
        assert!(r["baseline"].is_null());
        assert_eq!(r["rechecked"], 1);
    }
    q["minimum_artifact_level"] = json!(21);
    let e = execute_json(&q.to_string()).unwrap_err();
    assert!(e.reason.contains("excluded"), "{e}");
}

#[test]
fn a_partial_saved_build_locks_only_its_real_ids() {
    let mut q = six();
    q["initial_ids"] = json!(CURRENT);
    q["initial_ids"][0][2] = json!(-1);
    q["initial_ids"][1][2] = Value::Null;
    q["roles"][0] = json!({"lock_current":true});
    q["roles"][1] = json!({"lock_current":true});
    let result = run(&q);
    assert_eq!(result["candidates"], 6);
    assert_eq!(result["rechecked"], 6);
    assert_eq!(result["baseline"], Value::Null);
    assert_eq!(result["results"], run(&six())["results"]);
    q["initial_ids"][0][2] = json!(-2);
    assert_eq!(execute_json(&q.to_string()).unwrap_err().stage, "decode");
}

#[test]
fn time_limited_neighborhood_exhausts_small_pools_without_double_counting() {
    let mut q = six();
    let all = run(&q);
    q["search_duration_ms"] = json!(60000);
    q["threads"] = json!(2);
    let timed = run(&q);
    assert_eq!(timed["complete"], true);
    assert_eq!(timed["evaluated"], 6);
    assert_eq!(timed["results"], all["results"]);
}

#[test]
fn missing_equipped_build_drops_only_the_comparison_and_huge_domains_are_not_materialized() {
    let mut q = basic();
    q["team"]["profiles"][0]["artifacts"] = json!([]);
    q["max_evaluations"] = json!(1);
    let saved = q["inventory"].as_array().unwrap().clone();
    for copy in 1..6 {
        for a in &saved {
            let mut extra = a.clone();
            extra["id"] = json!(copy * 1000 + a["id"].as_u64().unwrap());
            q["inventory"].as_array_mut().unwrap().push(extra);
        }
    }
    let r = run(&q);
    assert_eq!(r["candidate_space_known"], false);
    assert_eq!(r["evaluated"], 1);
    assert_eq!(r["rechecked"], 1);
    assert_eq!(r["baseline"], Value::Null);
    assert_eq!(r["complete"], false);
}

#[test]
fn candidate_batch_keeps_each_contact_and_agrees_with_all_four_lunar_references() {
    let q = basic();
    let mut batch = json!({"operation":"joint_batch","inventory":q["inventory"],
        "candidates":[CURRENT],"verify":true,"detail":true});
    let scores: Value = serde_json::from_str(SCORES).unwrap();
    let extremes: Value = serde_json::from_str(EXTREMES).unwrap();
    for (key, expected) in [
        (16400, &scores["16400"]),
        (16300, &scores["16300"]),
        (0, &extremes["0"]),
        (6, &extremes["6"]),
    ] {
        let mut team = q["team"].clone();
        if key > 10 {
            let event = team["rotation"]["axis"]["timeline"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|v| v["id"] == "normal-2-4")
                .unwrap();
            event["timeMs"] = json!(key);
        } else {
            team["rotation"]["characters"] = expected["characters"].clone();
            for i in 0..4 {
                team["profiles"][i]["character"] = expected["characters"][i].clone();
            }
        }
        batch["team"] = team;
        let r = run(&batch);
        assert_eq!(r["verified"], 1);
        let row = &r["rows"][0];
        assert_eq!(row["branches"], 1);
        assert_eq!(row["probability_mass"], 1.);
        close(&row["damage"], &expected["damage"]);
        close(&row["dps"], &expected["dps"]);
        assert_eq!(
            row["paths"][0]["report"]["hits"].as_array().unwrap().len(),
            expected["hits"].as_array().unwrap().len()
        );
        for i in 0..4 {
            close(&row["contributions"][i], &expected["contributions"][i]);
        }
    }
    batch["candidates"][0][1][0] = json!(1);
    let err = execute_json(&batch.to_string()).unwrap_err();
    assert!(err.field.contains("candidates[0].ids[1][0]"), "{err}");
}
