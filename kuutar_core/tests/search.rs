use kuutar_core::{execute_json, execute_json_with_control, SearchControl, SearchProgress};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};

const MAVUIKA: &str = include_str!("../../docs/specs/native-rust-kernel/baseline/search.json");
const SINGLE: &str = include_str!("../../docs/specs/native-rust-kernel/baseline/single.json");

fn run(request: &Value) -> Value {
    execute_json(&request.to_string()).unwrap()
}
fn mavuika() -> Value {
    let b: Value = serde_json::from_str(MAVUIKA).unwrap();
    let mut input = b["input"].clone();
    let constraint = input.as_object_mut().unwrap().remove("constraint").unwrap();
    input["artifacts"] = json!([]);
    json!({"operation":"search","input":input,"constraint":constraint,"inventory":b["inventory"],
    "limit":100,"source":b["targets"]["ordinary"],"verify":true})
}
fn citlali() -> Value {
    let b: Value = serde_json::from_str(SINGLE).unwrap();
    let case = &b["cases"]["citlali"];
    let mut input = case["input"].clone();
    input["artifacts"] = json!([]);
    json!({"operation":"search","input":input,"source":case["state_source"],
    "limit":2,"inventory":b["inventory"],"verify":true})
}
fn close(a: &Value, b: &Value) {
    let (actual, expected) = (a.as_f64().unwrap(), b.as_f64().unwrap());
    assert!(
        (actual - expected).abs() <= 1e-8 * expected.abs().max(1.),
        "{actual} != {expected}"
    );
}

#[test]
fn every_mavuika_score_matches_an_independent_hit_and_the_reference_top_hundred() {
    let b: Value = serde_json::from_str(MAVUIKA).unwrap();
    let mut q = mavuika();
    q["limit"] = json!(1024);
    q["algorithm"] = json!("exhaustive");
    let all = run(&q);
    assert_eq!(all["candidates"], 1024);
    assert_eq!(all["verified"], 1024);
    assert_eq!(all["rechecked"], 1024);
    let rows = all["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1024);
    for (row, expected) in rows.iter().zip(b["top"].as_array().unwrap()) {
        // Public WASM can change the last few bits for the same input.
        // Check each rank's score AND the equipment and score at that rank
        // within the retained set, without defining a fuzzy heap comparator.
        let ids = json!(&expected.as_array().unwrap()[1..]);
        let same = rows[..100].iter().find(|r| r["ids"] == ids).unwrap();
        for actual in [&row["value"], &same["value"]] {
            assert!((actual.as_f64().unwrap() - expected[0].as_f64().unwrap()).abs() < 1e-10);
        }
    }
    let mut hit = json!({"operation":"hit","input":q["input"],"skill":b["skill"]});
    for row in rows {
        hit["input"]["artifacts"] = Value::Array(
            row["ids"]
                .as_array()
                .unwrap()
                .iter()
                .map(|id| q["inventory"][id.as_u64().unwrap() as usize - 1].clone())
                .collect(),
        );
        close(&run(&hit)["normal"]["expectation"], &row["value"]);
    }
    q["algorithm"] = json!("bounded");
    q["threads"] = json!(4);
    for variant in ["ordinary", "bare", "repeated", "separate"] {
        q["source"] = b["targets"][variant].clone();
        let batch = run(&q);
        assert_eq!(batch["verified"], 1024);
        assert_eq!(batch["complete"], true);
        let mut reference = q.clone();
        reference["algorithm"] = json!("exhaustive");
        reference["threads"] = json!(1);
        assert_eq!(batch["rows"], run(&reference)["rows"], "{variant}");
        for (a, b) in batch["rows"].as_array().unwrap().iter().zip(rows) {
            if matches!(variant, "ordinary" | "bare") {
                assert_eq!(a["ids"], b["ids"], "{variant}");
            }
            close(&a["value"], &b["value"]);
        }
    }
    q["limit"] = json!(100);
    q["source"] = Value::Null;
    q["goal"] = json!({"kind":"skill","skill":"Q1","branch":"normal","component":"e"});
    assert_eq!(run(&q)["rows"], json!(&rows[..100]));
}

#[test]
fn roster_bounds_filter_before_ranking_without_changing_combat_scores() {
    let mut q = mavuika();
    let mut gear = vec![];
    for (slot, rate) in [0.11, 0.085, 0.081, 0.081, 0.].into_iter().enumerate() {
        let mut item = q["inventory"][slot * 4].clone();
        item["set_name"] = json!("DisenchantmentInDeepShadow");
        item["sub_stats"] = json!([["CriticalRate", rate]]);
        gear.push(item);
    }
    // 5% base + 31.1% circlet + 35.7% rolls = 71.8% on the character card.
    q["input"]["artifacts"] = json!(gear);
    q["input"]["artifact_config"] = json!({"config_disenchantment_in_deep_shadow":{"rate":1}});
    let mut flower = gear[0].clone();
    flower["id"] = json!(25);
    flower["sub_stats"] = json!([["CriticalRate", 0.078]]);
    gear.push(flower);
    q["inventory"] = json!(gear);
    q["roster_bounds"] = json!({"critical":{"min":0.65,"max":0.70}});
    q["limit"] = json!(1);
    for algorithm in ["exhaustive", "bounded"] {
        q["algorithm"] = json!(algorithm);
        let result = run(&q);
        assert_eq!(result["original_in_range"], false);
        assert_eq!(result["matched"], 1);
        assert_eq!(result["rows"][0]["ids"][0], 25);
        let mut equipped = q["input"].clone();
        equipped["artifacts"][0] = q["inventory"][5].clone();
        let score = run(&json!({"operation":"score","input":equipped,"source":q["source"]}));
        assert_eq!(result["rows"][0]["value"], score["value"]);
    }
    q["source"] = Value::Null;
    q["goal"] = json!({"kind":"panel","metric":"critical","direction":"desc"});
    q["roster_bounds"] = json!({"critical":{"min":0.718,"max":0.718}});
    let result = run(&q);
    assert_eq!(result["original_in_range"], true);
    assert_eq!(result["rows"][0]["ids"][0], 1);
    close(&result["rows"][0]["value"], &json!(0.878));
}

#[test]
fn roster_ranges_use_display_precision_and_permanent_pairs_without_team_buffs() {
    let mut q = citlali();
    q["input"]["buffs"] = json!([{"name":"NahidaTalent1","config":{"NahidaTalent1":{"max_em":900}},"source":"Nahida","recipient":"Citlali"}]);
    for i in [0, 1] {
        q["inventory"][i]["set_name"] = json!("EmblemOfSeveredFate");
    }
    for i in [3, 4] {
        q["inventory"][i]["set_name"] = json!("WanderersTroupe");
    }
    // 115.2 ascension + 80 from the pair + 187 from sands displays as 382.
    q["roster_bounds"] = json!({
        "elemental_mastery":{"min":382,"max":382},
        "recharge":{"min":1.2,"max":1.2},
        "critical":{"min":0.361,"max":0.361}
    });
    let report = compare_algorithms(&q);
    assert_eq!(report["matched"], 1);
    assert_eq!(report["rows"][0]["ids"][2], 6);
    q["roster_bounds"]["elemental_mastery"] = json!({"min":383});
    assert_eq!(compare_algorithms(&q)["matched"], 0);
}

#[test]
fn filter_and_damage_threshold_use_base_mastery_even_with_reaction_mastery() {
    let mut q = citlali();
    q["input"]["buffs"] = json!([{"name":"NahidaTalent1","config":{"NahidaTalent1":{"max_em":900}},"source":"Nahida","recipient":"Citlali"}]);
    q["constraint"] = json!({"em_min":300,"panel_max":{"elemental_mastery":527}});
    let r = run(&q);
    assert_eq!(r["matched"], 1);
    assert_eq!(r["rows"][0]["ids"][2], 6);
    q["constraint"]["panel_max"]["elemental_mastery"] = json!(526);
    assert_eq!(run(&q)["matched"], 0);
    q["constraint"] = json!({});
    q["source"] = Value::Null;
    q["goal"] = json!({"kind":"panel","metric":"elemental_mastery","direction":"asc",
    "bounds":{"elemental_mastery":{"min":340,"max":527}}});
    let r = run(&q);
    assert_eq!(r["matched"], 2);
    close(&r["rows"][0]["value"], &json!(340));
    close(&r["rows"][1]["value"], &json!(527));
    q["filter"] = json!({"sand_main_stat":["ElementalMastery"]});
    assert_eq!(run(&q)["rows"][0]["ids"][2], 6);
    q["inventory"][5]["owner"] = json!("Amber");
    q["filter"]["exclude_equipped"] = json!(true);
    assert_eq!(run(&q)["candidates"], 0);
    q["inventory"][5]["owner"] = json!("Citlali");
    assert_eq!(run(&q)["candidates"], 1);
    q["inventory"][5]["omit"] = json!(true);
    assert_eq!(run(&q)["candidates"], 0);
}

#[test]
fn cancel_on_another_thread_preserves_partial_results_and_serial_progress() {
    let mut q = mavuika();
    q["threads"] = json!(4);
    let messages = Mutex::new(Vec::<SearchProgress>::new());
    let flag = AtomicBool::new(false);
    let r = execute_json_with_control(
        &q.to_string(),
        &SearchControl {
            cancelled: &flag,
            progress: &|p| {
                if p.covered >= 40 {
                    flag.store(true, Ordering::Release)
                }
                messages.lock().unwrap().push(p);
            },
        },
    )
    .unwrap();
    let log = messages.into_inner().unwrap();
    assert!(log
        .windows(2)
        .all(|pair| pair[0].covered <= pair[1].covered));
    assert_eq!(log[0].covered, 0);
    assert!(log.last().unwrap().cancelled);
    assert_eq!(r["complete"], false);
    assert!(r["covered"].as_u64().unwrap() < 1024);
    assert_eq!(r["covered"], r["evaluated"]);
    assert!(!r["rows"].as_array().unwrap().is_empty());
}

fn compare_algorithms(q: &Value) -> Value {
    let mut q = q.clone();
    q["algorithm"] = json!("exhaustive");
    q["threads"] = json!(1);
    let cpu = run(&q);
    q["algorithm"] = json!("bounded");
    let mut bounded = Value::Null;
    for threads in [3, 1] {
        q["threads"] = json!(threads);
        bounded = run(&q);
        assert_eq!(bounded["rows"], cpu["rows"]);
        assert_eq!(bounded["complete"], true);
        assert_eq!(bounded["candidates"], cpu["candidates"]);
        if bounded["matched_is_exact"] == true {
            assert_eq!(bounded["matched"], cpu["matched"]);
        }
        let accounted: u64 = [
            "evaluated",
            "pruned_by_set",
            "pruned_by_stats",
            "pruned_by_rank",
        ]
        .iter()
        .map(|&k| bounded[k].as_u64().unwrap())
        .sum();
        assert_eq!(bounded["covered"], accounted);
        assert_eq!(bounded["candidates"], accounted);
    }
    bounded
}

#[test]
fn interval_bounds_and_set_reachability_preserve_every_top_row() {
    let mut q = mavuika();
    q["source"] = Value::Null;
    q["limit"] = json!(10);
    q["goal"] = json!({"kind":"panel","metric":"critical_damage","direction":"desc"});
    let panel = compare_algorithms(&q);
    assert!(panel["pruned_by_rank"].as_u64().unwrap() > 0);
    assert_eq!(panel["matched_is_exact"], false);
    q["goal"]["direction"] = json!("asc");
    q["goal"]["bounds"] = json!({"critical_damage":{"min":1.25,"max":1.4},"recharge":{"max":2}});
    let panel = compare_algorithms(&q);
    assert!(panel["pruned_by_stats"].as_u64().unwrap() > 0);
    assert!(panel["matched"].as_u64().unwrap() > 0);
    for row in panel["rows"].as_array().unwrap() {
        assert!((1.25..=1.4).contains(&row["panel"]["critical_damage"].as_f64().unwrap()));
        assert!(row["panel"]["recharge"].as_f64().unwrap() <= 2.);
    }
    q["goal"] = Value::Null;
    q["source"] = json!("prop m = Mavuika.em\nresult = select(m>120, -(m-180)^2, 0)");
    let set = "GladiatorsFinale";
    for mode in [
        json!({"Set2":set}),
        json!({"Set4":set}),
        json!({"Set22":[set,set]}),
        json!({"Set22":[set,"WanderersTroupe"]}),
    ] {
        q["constraint"]["set_mode"] = mode;
        let scores = compare_algorithms(&q);
        assert!(scores["pruned_by_set"].as_u64().unwrap() > 0);
        assert_eq!(scores["pruned_by_rank"], 0);
        assert_eq!(scores["rows"].as_array().unwrap().len(), 10);
    }
}

#[test]
fn zero_negative_and_conditional_targets_do_not_drop_or_reorder_ties() {
    let mut q = mavuika();
    q["inventory"].as_array_mut().unwrap().reverse();
    for n in [0, -12] {
        q["source"] = json!(format!("result = {n}"));
        let r = compare_algorithms(&q);
        assert_eq!(r["matched"], 1024);
        for (i, row) in r["rows"].as_array().unwrap().iter().enumerate() {
            assert_eq!(row["value"].as_f64().unwrap(), n as f64);
            assert_eq!(
                row["ids"],
                json!([
                    1,
                    5 + i / 64,
                    9 + (i / 16) % 4,
                    13 + (i / 4) % 4,
                    17 + i % 4
                ])
            );
        }
    }
    let mut two = citlali();
    for scope in ["", "state base = { buffs: [] }\n"] {
        let suffix = if scope.is_empty() { "" } else { " @base" };
        two["source"]=json!(format!("{scope}dmg h = Citlali.EShield{suffix}\nprop m = Citlali.em\nresult = select(m>200, -h.normal.e, 0)"));
        let r = compare_algorithms(&two);
        assert_eq!(r["rows"][0]["ids"][2], 3);
        assert_eq!(r["rows"][0]["value"], 0.);
        assert_eq!(r["rows"][1]["ids"][2], 6);
        close(&r["rows"][1]["value"], &json!(-6182.056));
    }
}

#[test]
fn retained_equipment_has_one_panel_in_all_five_paths_in_any_order() {
    let mut q = mavuika();
    let ids = [4, 8, 12, 15, 20];
    let gear: Vec<_> = ids
        .iter()
        .map(|&id: &usize| q["inventory"][id - 1].clone())
        .collect();
    q["inventory"] = json!(gear);
    let score = run(&q)["rows"][0]["value"].clone();
    let mut input = q["input"].clone();
    input["artifacts"] = json!(gear);
    let panel = run(&json!({"operation":"panel","input":input}));
    assert_eq!(panel["critical_damage"], 1.38);
    assert_eq!(panel["critical"], 0.516);
    close(&panel["atk"], &json!(1725.4));
    for source in ["artifact/8", "artifact/12", "GladiatorsFinale"] {
        assert!(panel["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["source"] == source));
    }
    for _ in 0..2 {
        let hit =
            run(&json!({"operation":"hit","input":input,"skill":{"index":19,"config":"NoConfig"}}));
        let dsl = run(&json!({"operation":"dsl","input":input,"source":q["source"]}));
        let gain = run(
            &json!({"operation":"gain","input":input,"source":q["source"],
            "stat":"CriticalDamage","step":0.062,"count":1}),
        );
        assert_eq!(run(&json!({"operation":"panel","input":input})), panel);
        assert_eq!(score, hit["normal"]["expectation"]);
        assert_eq!(score, dsl["result"]);
        assert_eq!(score, gain["base"]);
        input["artifacts"].as_array_mut().unwrap().reverse();
    }
}

#[test]
fn warehouse_exclusions_and_partial_search_report_the_actual_candidate_space() {
    let mut q = mavuika();
    q["filter"] = json!({"sand_main_stat":["ATKPercentage"],"goblet_main_stat":["HydroBonus"],
       "head_main_stat":["CriticalRate"],"min_star":5,"min_artifact_level":16,
       "excluded_ids":[1],"reserved_ids":[2],"excluded_owners":["Kaeya"]});
    q["inventory"][2]["equipped_by"] = json!("Kaeya");
    q["inventory"][4]["level"] = json!(15);
    q["inventory"][5]["star"] = json!(4);
    let report = compare_algorithms(&q);
    assert_eq!(report["candidates"], 16);
    q["time_limit_ms"] = json!(0);
    let report = run(&q);
    assert_eq!(report["complete"], false);
    assert_eq!(report["cancelled"], false);
    assert_eq!(report["timed_out"], true);
    assert_eq!(report["covered"], 0);
}

#[test]
fn unsupported_fields_and_scoring_errors_remain_visible_at_the_entry_point() {
    let mut q = citlali();
    q["inventory"][0]["mystery"] = json!(5);
    let err = execute_json(&q.to_string()).unwrap_err();
    assert_eq!(err.stage, "decode");
    assert!(err.reason.contains("mystery"), "{err}");
    let mut q = citlali();
    q["goal"] = json!({"kind":"panel","metric":"hp","direction":"asc"});
    assert_eq!(execute_json(&q.to_string()).unwrap_err().field, "goal");
    q["goal"] = Value::Null;
    q["source"] = json!("prop m = Citlali.em\nresult = 1/(m-115)");
    let err = execute_json(&q.to_string()).unwrap_err();
    assert!(err.field.contains("candidate[1, 2, 3, 4, 5]"), "{err}");
    q["constraint"] = json!({"em_min":116});
    assert_eq!(run(&q)["matched"], 1);
}

#[test]
fn panel_bounds_handle_repeated_rolls_and_signed_inputs_without_pruning_ties() {
    let mut q = mavuika();
    q["source"] = Value::Null;
    q["constraint"] = json!({});
    for (i, piece) in q["inventory"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let rolls = piece["sub_stats"].as_array_mut().unwrap();
        rolls.push(json!(["CriticalRate", -0.05]));
        rolls.push(json!(["CriticalRate", i as f64 / 50.]));
        rolls.push(json!(["ElementalMastery", -10.]));
        rolls.push(json!(["ATKPercentage", 0.4 - i as f64 / 20.]));
    }
    for metric in [
        "hp",
        "atk",
        "def",
        "critical",
        "critical_damage",
        "recharge",
        "elemental_mastery",
    ] {
        q["goal"] = json!({"kind":"panel","metric":metric,"direction":"desc"});
        let r = compare_algorithms(&q);
        let threshold = r["rows"][99]["value"].clone();
        q["goal"]["bounds"][metric] = json!({"min":threshold,"max":threshold});
        let exact = compare_algorithms(&q);
        assert!(exact["matched"].as_u64().unwrap() > 0);
        assert!(exact["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["value"] == threshold));
    }
    q["goal"] = json!({"kind":"panel","metric":"critical","direction":"desc"});
    assert!(run(&q)["rows"][0]["value"].as_f64().unwrap() > 1.);
    q["constraint"] = json!({"crit_min":1.001});
    assert_eq!(compare_algorithms(&q)["matched"], 0);
}

#[test]
fn panel_gain_and_skill_gain_both_recompute_the_selected_build() {
    let q = citlali();
    let mut req = json!({"operation":"gain","input":q["input"],
        "goal":{"kind":"panel","metric":"elemental_mastery","direction":"asc"},
        "stat":"ElementalMastery","step":23,"count":2});
    req["input"]["artifacts"] = json!(&q["inventory"].as_array().unwrap()[..5]);
    let gain = run(&req);
    assert_eq!(gain["base"], 115.);
    assert_eq!(gain["points"][1]["value"], 161.);
    req["goal"] = json!({"kind":"skill","skill":"EShield","branch":"normal","component":"e"});
    let shield = run(&req);
    close(&shield["base"], &json!(4243.24));
    close(&shield["points"][0]["delta"], &json!(238.464));
}
