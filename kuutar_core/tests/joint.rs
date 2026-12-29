use kuutar_core::{execute_json, execute_json_with_control, SearchControl, SearchProgress};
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

fn party(sample: &str, limit: usize) -> Value {
    let input: Value = serde_json::from_str(sample).unwrap();
    let team = &input["team"];
    let inventory: Vec<_> = team["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["artifacts"].as_array().unwrap())
        .collect();
    json!({"operation":"joint","team":team,"inventory":inventory,"limit":limit})
}

fn basic() -> Value {
    party(INPUT, 6)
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
fn set_selection_is_independent_for_each_role_and_survives_swaps() {
    let mut q = six();
    let a = "GladiatorsFinale";
    let b = "EmblemOfSeveredFate";
    let c = "WanderersTroupe";
    for (r, sets) in [[a, a, a, a, b], [b, b, b, a, c]].iter().enumerate() {
        for (k, name) in sets.iter().enumerate() {
            q["inventory"][r * 5 + k]["set_name"] = json!(name);
            q["team"]["profiles"][r]["artifacts"][k]["set_name"] = json!(name);
        }
    }
    q["inventory"][20]["set_name"] = json!(c);
    q["roles"][0]["constraint"] = json!({"set_mode":{"Selection":{
        "names":[],"four":false,"pairs":false,"loose":true
    }}});
    q["roles"][1]["constraint"] = json!({"set_mode":{"Selection":{
        "names":[a,b,"NoblesseOblige"],"four":false,"pairs":true,"loose":true
    }}});
    let mut expected = CURRENT;
    expected[0][2] = 403;
    expected[1][2] = 3;
    for timed in [false, true] {
        if timed {
            q["time_limit_ms"] = json!(10000);
        }
        let result = run(&q);
        assert_eq!(result["legal_teams"], 1);
        assert_eq!(result["results"][0]["ids"], json!(expected));
    }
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
fn short_search_can_meet_recharge_limits_requiring_multiple_roles_to_change() {
    let mut q = basic();
    q["roles"] = json!([
        {"constraint":{"recharge_min":1.2}}, {"constraint":{"recharge_min":1.0}},
        {"constraint":{"recharge_min":1.6}}, {"constraint":{"recharge_min":2.5}}
    ]);
    q["max_evaluations"] = json!(500);
    let items = q["inventory"].as_array_mut().unwrap();
    for item in items.iter_mut() {
        item["sub_stats"] = json!([]);
    }
    // Two spare sets. Four 25% rolls and a 51.8% sand reach 251.8%.
    for id in 401..=410 {
        let mut piece = items[(id - 401) % 5].clone();
        piece["id"] = json!(id);
        if id % 5 == 3 {
            piece["main_stat"] = json!(["Recharge", 0.518]);
        } else {
            piece["sub_stats"] = json!([["Recharge", 0.25]]);
        }
        items.push(piece);
    }
    let output = run(&q);
    assert!(!output["results"].as_array().unwrap().is_empty());
    for row in output["results"].as_array().unwrap() {
        for (role, required) in [0.2, 0., 0.6, 1.5].iter().enumerate() {
            let bonus: f64 = row["ids"][role].as_array().unwrap().iter()
                .filter(|id| id.as_u64().unwrap() > 400)
                .map(|id| if id.as_u64().unwrap() % 5 == 3 { 0.518 } else { 0.25 })
                .sum();
            assert!(bonus >= *required);
        }
    }
}

#[test]
fn joint_ranges_use_each_candidates_character_card_before_team_resonance() {
    let mut q = party(
        include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json"),
        2,
    );
    q["roles"] = json!([
        {"locked_ids":[1,2,4,5]},
        {"lock_current":true}, {"lock_current":true}, {"lock_current":true}
    ]);
    let mut spare = q["inventory"][2].clone();
    spare["id"] = json!(403);
    spare["sub_stats"] = json!([["HPFixed", 1000], ["CriticalRate", 0.0499]]);
    q["inventory"].as_array_mut().unwrap().push(spare);
    let unfiltered = run(&q);
    assert_eq!(unfiltered["legal_teams"], 2);
    // Skirk displays 12,417 + 4,780 HP. Hydro resonance pushes even the
    // original build past 18,000 in combat, but only the spare qualifies.
    q["roles"][0]["constraint"] = json!({"hp_min":18000});
    let filtered = run(&q);
    assert_eq!(filtered["legal_teams"], 1);
    let spare_row = unfiltered["results"].as_array().unwrap().iter()
        .find(|row| row["ids"][0][2] == 403).unwrap();
    assert_eq!(&filtered["results"][0], spare_row);
    // 9.99% displays as 10.0%. The other roles have independent thresholds.
    q["roles"][0]["constraint"] = json!({"crit_min":0.1,"panel_max":{"critical":0.1}});
    q["roles"][1]["constraint"] = json!({"crit_damage_min":0.5});
    q["roles"][2]["constraint"] = json!({"recharge_min":2.0});
    q["roles"][3]["constraint"] = json!({"em_min":100});
    assert_eq!(run(&q)["results"], filtered["results"]);
    q["roles"][3]["constraint"]["em_min"] = json!(101);
    assert_eq!(run(&q)["legal_teams"], 0);
}

#[test]
fn role_filters_locks_and_panel_limits_are_enforced_before_ranking() {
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
fn live_dps_tracks_the_selected_metric_before_search_finishes() {
    for metric in ["expectation", "critical", "non_critical"] {
        let mut q = six();
        q["metric"] = json!(metric);
        q["objective"] = json!("dps");
        q["threads"] = json!(2);
        let updates = Mutex::new(Vec::new());
        let result = execute_json_with_control(
            &q.to_string(),
            &SearchControl {
                cancelled: &AtomicBool::new(false),
                progress: &|p| updates.lock().unwrap().push(json!(p)),
            },
        )
        .unwrap();
        let trace = updates.into_inner().unwrap();
        assert!(trace[0]["best_dps"].is_null());
        assert!(trace
            .iter()
            .any(|p| p["complete"] == false && p["best_dps"].is_number()));
        let values: Vec<_> = trace
            .iter()
            .filter(|p| p["matched"] != 0)
            .map(|p| p["best_dps"].as_f64().unwrap())
            .collect();
        assert!(values.windows(2).all(|pair| pair[0] <= pair[1]));
        close(
            &trace.last().unwrap()["best_dps"],
            &result["results"][0]["value"],
        );
    }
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

fn freeze_party() -> Value {
    party(
        include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json"),
        1,
    )
}

fn add_equivalent_circlets(items: &mut Vec<Value>) {
    for id in 500..516 {
        let mut copy = items[14].clone();
        copy["id"] = json!(id);
        items.push(copy);
    }
}

fn direct_damage(q: &Value, ids: &Ids) -> f64 {
    run(&json!({"operation":"team", "team":selected(q, ids)}))["damage"]
        .as_f64()
        .unwrap()
}

#[test]
fn short_search_combines_improvements_on_different_characters() {
    let mut q = freeze_party();
    q["roles"] = json!([
        {"locked_ids":[2,4,5]}, {"locked_ids":[101,103,104,105]},
        {"locked_ids":[201,202,203,204]}, {"lock_current":true}
    ]);
    let items = q["inventory"].as_array_mut().unwrap();
    for (index, id) in [(0, 401), (6, 402), (2, 403)] {
        let mut upgrade = items[index].clone();
        upgrade["id"] = json!(id);
        upgrade["sub_stats"]
            .as_array_mut()
            .unwrap()
            .push(json!(["CriticalRate", 0.1]));
        items.push(upgrade);
    }
    // Several equivalent circlets must not monopolise the remaining budget.
    add_equivalent_circlets(items);

    let mut combined = CURRENT;
    combined[0][0] = 401;
    combined[1][1] = 402;
    combined[0][2] = 403;
    let best = direct_damage(&q, &combined);
    for (role, slot) in [(0, 0), (1, 1), (0, 2)] {
        let mut pair = combined;
        pair[role][slot] = CURRENT[role][slot];
        assert!(best > direct_damage(&q, &pair));
    }

    q["limit"] = json!(136);
    q["max_evaluations"] = json!(32);
    let mut prefix = None;
    for threads in [1, 4] {
        q["threads"] = json!(threads);
        let result = run(&q);
        assert_eq!(result["candidates"], 136);
        assert_eq!(result["evaluated"], 32);
        assert_eq!(result["global_optimum"], false);
        assert_eq!(result["results"][0]["damage"], best);
        assert_eq!(result["results"][0]["ids"], json!(combined));
        let rows = &result["results"];
        assert_eq!(rows, prefix.get_or_insert_with(|| rows.clone()));
    }

    // Continuing past the local rounds must cover exactly the same
    // assignments, scores and ties as an exhaustive traversal.
    q.as_object_mut().unwrap().remove("max_evaluations");
    let exact = run(&q);
    q["time_limit_ms"] = json!(60000);
    let full = run(&q);
    assert_eq!(full["complete"], true);
    assert_eq!(full["evaluated"], 136);
    assert_eq!(full["results"], exact["results"]);
}

#[test]
fn short_search_can_gain_a_four_piece_effect_despite_losing_each_single_swap() {
    let mut q = freeze_party();
    q["roles"] = json!([{"locked_ids":[5]}, {"lock_current":true},
        {"lock_current":true}, {"lock_current":true}]);
    let items = q["inventory"].as_array_mut().unwrap();
    for slot in 0..4 {
        let mut alternative = items[slot].clone();
        alternative["id"] = json!(401 + slot);
        alternative["set_name"] = json!("BlizzardStrayer");
        items.push(alternative);
        items[slot]["sub_stats"]
            .as_array_mut()
            .unwrap()
            .push(json!(["CriticalRate", 0.031]));
    }
    let mut all = Vec::new();
    for mask in 0u32..16 {
        let mut ids = CURRENT;
        for slot in 0..4 {
            if mask & (1 << slot) != 0 {
                ids[0][slot] += 400;
            }
        }
        all.push(direct_damage(&q, &ids));
    }
    for single in [1, 2, 4, 8] {
        assert!(all[single] < all[0]);
    }
    assert!(all[..15].iter().all(|&v| v < all[15]));
    q["max_evaluations"] = json!(8);
    let limited = run(&q);
    assert_eq!(limited["evaluated"], 8);
    assert_eq!(limited["global_optimum"], false);
    assert_eq!(limited["results"][0]["damage"], all[15]);
}

#[test]
fn short_search_can_replace_a_pair_when_both_single_swaps_lose() {
    let mut q = freeze_party();
    q["roles"] = json!([{"locked_ids":[3,4,5]}, {"lock_current":true},
        {"locked_ids":[201,202,203,204]}, {"lock_current":true}]);
    let items = q["inventory"].as_array_mut().unwrap();
    for slot in 0..2 {
        let mut alt = items[slot].clone();
        alt["id"] = json!(401 + slot);
        alt["set_name"] = json!("BlizzardStrayer");
        items.push(alt);
        items[slot]["sub_stats"]
            .as_array_mut()
            .unwrap()
            .push(json!(["CriticalRate", 0.01]));
    }
    add_equivalent_circlets(items);
    let mut both = CURRENT;
    both[0][0] = 401;
    both[0][1] = 402;

    let best = direct_damage(&q, &both);
    assert!(best > direct_damage(&q, &CURRENT));
    for slot in 0..2 {
        let mut single = CURRENT;
        single[0][slot] = both[0][slot];
        assert!(direct_damage(&q, &single) < direct_damage(&q, &CURRENT));
    }
    q["max_evaluations"] = json!(32);
    let result = run(&q);
    assert_eq!(result["evaluated"], 32);
    assert_eq!(result["results"][0]["damage"], best);
}

#[test]
fn a_mixed_inventory_prioritizes_upgraded_pieces_then_reopens_every_slot() {
    let mut q = freeze_party();
    q["roles"] = json!([{"locked_ids":[2,3,4,5]}, {"lock_current":true},
        {"lock_current":true}, {"lock_current":true}]);
    let items = q["inventory"].as_array_mut().unwrap();
    for (id, level, crit) in [(401, 16, 0.12), (402, 20, 0.06)] {
        let mut flower = items[0].clone();
        flower["id"] = json!(id);
        flower["level"] = json!(level);
        flower["sub_stats"]
            .as_array_mut()
            .unwrap()
            .push(json!(["CriticalRate", crit]));
        items.push(flower);
    }
    q["max_evaluations"] = json!(2);
    let short = run(&q);
    assert_eq!(short["results"][0]["ids"][0][0], 402);
    assert_eq!(short["complete"], false);

    q.as_object_mut().unwrap().remove("max_evaluations");
    let exact = run(&q);
    assert_eq!(exact["results"][0]["ids"][0][0], 401);
    q["time_limit_ms"] = json!(60000);
    let full = run(&q);
    assert_eq!(full["results"], exact["results"]);
    assert_eq!(full["evaluated"], 3);
    assert_eq!(full["complete"], true);
}

#[cfg(feature = "numeric")]
#[test]
fn device_cancellation_keeps_a_full_batch_across_feedback_rounds() {
    use kuutar_core::numeric::{self, Candidate, JointScorer, Summary};

    // Run the device protocol with the CPU oracle, without requiring a GPU.
    struct Device(Value);
    impl JointScorer for Device {
        fn max_batch(&self) -> usize {
            128
        }

        fn score_batch(&mut self, rows: Vec<Candidate>) -> kuutar_core::Result<Vec<Summary>> {
            assert!(!rows.is_empty() && rows.len() <= self.max_batch());
            let ids: Vec<_> = rows.into_iter().map(|c| c.ids).collect();
            let scores = run(&json!({"operation":"joint_batch","team":self.0["team"],
                "inventory":self.0["inventory"],"candidates":ids}));
            Ok(scores["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| Summary {
                    damage: row["damage"].as_f64().unwrap(),
                    dps: row["dps"].as_f64().unwrap(),
                    duration: row["duration"].as_f64().unwrap(),
                    branches: row["branches"].as_u64().unwrap() as usize,
                    probability_mass: row["probability_mass"].as_f64().unwrap(),
                    contributions: serde_json::from_value(row["contributions"].clone()).unwrap(),
                    critical: serde_json::from_value(row["critical"].clone()).unwrap(),
                    non_critical: serde_json::from_value(row["non_critical"].clone()).unwrap(),
                })
                .collect())
        }
    }

    let mut q = six();
    q.as_object_mut().unwrap().remove("roles");
    q["max_evaluations"] = json!(128);
    let prefix = run(&q);
    q.as_object_mut().unwrap().remove("operation");
    q["max_evaluations"] = json!(512);
    let cancel = AtomicBool::new(false);
    let stopped = numeric::joint(
        q.clone(),
        &SearchControl {
            cancelled: &cancel,
            progress: &|p| {
                if p.evaluated == 1 {
                    cancel.store(true, Ordering::Release);
                }
            },
        },
        &mut Device(q),
    )
    .unwrap();
    assert_eq!(stopped["evaluated"], 128);
    assert_eq!(stopped["cancelled"], true);
    assert_eq!(stopped["global_optimum"], false);
    assert_eq!(stopped["results"], prefix["results"]);
}
