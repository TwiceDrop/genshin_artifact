use kuutar_core::execute_json;
use serde_json::{json, Value};

fn fixture() -> Value {
    let data: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/search.json"
    ))
    .unwrap();
    let mut input = data["input"].clone();
    input.as_object_mut().unwrap().remove("constraint");
    input["artifacts"] = json!([]);
    json!({
        "operation":"search","input":input,"allow_partial":true,"limit":4,"verify":true,
        "source":data["targets"]["ordinary"],"inventory":data["inventory"]
    })
}

#[test]
fn ascending_panel_requires_a_complete_original_even_without_bounds() {
    let mut q = fixture();
    q.as_object_mut().unwrap().remove("source");
    q["goal"] = json!({"kind":"panel","metric":"hp","direction":"asc"});
    q["roster_bounds"] = json!({});
    let gear: Vec<_> = (0..5).map(|slot| q["inventory"][slot * 4].clone()).collect();
    for count in [0, 4, 5] {
        q["input"]["artifacts"] = json!(&gear[5 - count..]);
        let result = execute_json(&q.to_string()).unwrap();
        assert_eq!(result["original_in_range"], count == 5);
        assert!(result["rows"][0]["ids"].as_array().unwrap().iter().all(|id| !id.is_null()));
    }
}

/// Missing sands and goblet, a fixed feather, and a tie across the fourth
/// place cutoff. The input order intentionally differs from the ID order.
#[test]
fn sparse_search_keeps_slot_order_and_ties_when_prefixes_change() {
    let mut q = fixture();
    let item = |index: usize, id: u64, em: u64| {
        let mut item = q["inventory"][index].clone();
        item["id"] = json!(id);
        item["sub_stats"] = json!([["ElementalMastery", em]]);
        item
    };
    q["inventory"] = json!([
        item(0, 48, 60),
        item(0, 11, 100),
        item(1, 33, 100),
        item(0, 21, 10),
        item(4, 87, 5),
        item(16, 66, 20),
        item(16, 14, 40),
        item(17, 81, 40)
    ]);
    q["source"] = json!("prop m = Mavuika.em\nresult = m");
    for algorithm in ["exhaustive", "bounded"] {
        for threads in [1, 3] {
            q["algorithm"] = json!(algorithm);
            q["threads"] = json!(threads);
            for (constraint, matches, fourth) in [
                (
                    json!({}),
                    12,
                    json!({"ids":[33,87,null,null,81],"value":145.}),
                ),
                (
                    json!({"set_mode":{"Set2":"GladiatorsFinale"},"em_min":100.}),
                    7,
                    json!({"ids":[11,87,null,null,66],"value":125.}),
                ),
            ] {
                q["constraint"] = constraint;
                let result = execute_json(&q.to_string()).unwrap();
                assert_eq!(result["covered"], 12);
                assert_eq!(result["matched"], matches);
                assert_eq!(result["verified"], matches);
                assert_eq!(
                    result["rows"],
                    json!([
                        {"ids":[11,87,null,null,14],"value":145.},
                        {"ids":[11,87,null,null,81],"value":145.},
                        {"ids":[33,87,null,null,14],"value":145.},
                        fourth
                    ])
                );
            }
        }
    }
}

#[test]
fn uneven_blocks_keep_every_build_and_the_canonical_roll_order() {
    let mut q = fixture();
    let mut extra = q["inventory"][16].clone();
    extra["id"] = json!(0);
    extra["sub_stats"] = json!([["ElementalMastery", 0.125], ["ElementalMastery", -0.25]]);
    let pieces = q["inventory"].as_array_mut().unwrap();
    pieces.push(extra);
    pieces.reverse();
    q["limit"] = json!(1280);
    q["algorithm"] = json!("exhaustive");
    let reference = execute_json(&q.to_string()).unwrap();
    assert_eq!(reference["rows"].as_array().unwrap().len(), 1280);
    q["algorithm"] = json!("bounded");
    for n in [1, 3, 5] {
        q["threads"] = json!(n);
        let result = execute_json(&q.to_string()).unwrap();
        assert_eq!(result["verified"], 1280);
        assert_eq!(result["rows"], reference["rows"]);
    }
}

#[test]
fn original_gear_must_meet_the_requested_set_even_when_it_scores_higher() {
    let mut q = fixture();
    q.as_object_mut().unwrap().remove("source");
    q["roster_bounds"] = json!({"recharge":{"min":1.0}});
    let (a, b) = ("ViridescentVenerer", "GladiatorsFinale");
    // The original 3+2 has the Gladiator ATK bonus. Only the replacement
    // flower can complete the requested four-piece, losing that bonus.
    let mut gear = [0, 4, 8, 12, 16].map(|i: usize| q["inventory"][i].clone());
    for (piece, set) in gear.iter_mut().zip([b, a, b, a, a]) {
        piece["set_name"] = json!(set);
    }
    q["input"]["artifacts"] = json!(gear);
    let mut flower = gear[0].clone();
    flower["id"] = json!(25);
    flower["set_name"] = json!(a);
    q["inventory"] = json!([gear[0], gear[1], gear[2], gear[3], gear[4], flower]);
    for goal in [
        json!({"name":"MaxATK","params":"NoConfig","use_dsl":false}),
        json!({"kind":"panel","metric":"atk","direction":"desc"}),
    ] {
        q["goal"] = goal;
        for algorithm in ["bounded", "exhaustive"] {
            q["algorithm"] = json!(algorithm);
            q["constraint"] = json!({"set_mode":{"Set4":a}});
            let four = execute_json(&q.to_string()).unwrap();
            assert_eq!(four["rows"][0]["ids"][0], 25);
            assert_eq!(four["original_in_range"], false);
            q["constraint"] = json!({"set_mode":{"Selection":{
                "names":[a,b], "four":false, "pairs":true, "loose":false
            }}});
            let pairs = execute_json(&q.to_string()).unwrap();
            assert_eq!(pairs["original_in_range"], true);
            assert_eq!(pairs["rows"][0]["ids"][0], 1);
            assert!(pairs["rows"][0]["value"].as_f64().unwrap()
                > four["rows"][0]["value"].as_f64().unwrap());
        }
    }
}

#[test]
fn set_selection_partitions_builds_before_ranking() {
    let mut q = fixture();
    for slot in q["inventory"].as_array_mut().unwrap().chunks_exact_mut(4) {
        slot[3]["set_name"] = json!("NoblesseOblige");
    }
    let names = ["GladiatorsFinale", "EmblemOfSeveredFate", "WanderersTroupe"];
    // Four distinct options per slot. Each four-piece has 16 layouts, each
    // unordered pair has 20 layouts of 3+2 and 60 of 2+2+1.
    for (four, pairs, loose, named, count) in [
        (true, false, false, false, 64),
        (false, true, false, false, 480),
        (false, false, true, false, 480),
        (true, true, false, false, 544),
        (true, false, true, false, 544),
        (false, true, true, false, 960),
        (true, true, true, false, 1024),
        (true, true, true, true, 288),
        (false, true, true, true, 240),
        (false, false, true, true, 0),
    ] {
        q["constraint"] = json!({"set_mode":{"Selection":{
            "names":if named { &names[..] } else { &[][..] }, "four":four,"pairs":pairs,"loose":loose
        }}});
        q["algorithm"] = json!("exhaustive");
        let reference = execute_json(&q.to_string()).unwrap();
        assert_eq!(reference["matched"], count);
        q["algorithm"] = json!("bounded");
        let result = execute_json(&q.to_string()).unwrap();
        assert_eq!(result["covered"], 1024);
        assert_eq!(result["matched"], count);
        assert_eq!(result["rows"], reference["rows"]);
    }
}

#[test]
fn set_selection_preserves_filtered_top_rows_in_large_and_partial_searches() {
    let mut q = fixture();
    let extra = q["inventory"].as_array().unwrap().iter().map(|a| {
        let mut other = a.clone();
        other["id"] = json!(a["id"].as_u64().unwrap() + 100);
        other["set_name"] = json!("NoblesseOblige");
        other
    }).collect::<Vec<_>>();
    q["inventory"].as_array_mut().unwrap().extend(extra);
    q.as_object_mut().unwrap().remove("source");
    q["verify"] = json!(false);
    q["threads"] = json!(2);
    q["constraint"] = json!({"set_mode":{"Selection":{
        "names":["GladiatorsFinale","EmblemOfSeveredFate","WanderersTroupe"],
        "four":false,"pairs":true,"loose":true
    }}});
    for goal in [
        json!({"kind":"panel","metric":"atk","direction":"asc"}),
        json!({"name":"MaxATK","params":"NoConfig","use_dsl":false}),
    ] {
        q["goal"] = goal;
        q["algorithm"] = json!("exhaustive");
        let reference = execute_json(&q.to_string()).unwrap();
        q["algorithm"] = json!("bounded");
        let result = execute_json(&q.to_string()).unwrap();
        assert_eq!(result["covered"], 32768);
        assert!(result["pruned_by_set"].as_u64().unwrap() > 0);
        assert_eq!(result["rows"], reference["rows"]);
        assert_eq!(result["rows"].as_array().unwrap().len(), 4);
    }
    q["inventory"].as_array_mut().unwrap().retain(|a| a["slot"] != "Head");
    let result = execute_json(&q.to_string()).unwrap();
    assert_eq!(result["matched"], 54); // 6 * (2² + 2² + 1) ways to make two pairs.
    assert!(result["rows"][0]["ids"][4].is_null());
}

#[test]
fn required_set_groups_keep_every_build_and_its_other_set_bonuses() {
    let mut q = fixture();
    q["limit"] = json!(1024);
    // Each slot has exactly one of each of four sets. Even when two sets
    // are not requested, their different bonuses must still affect scores.
    let pieces = q["inventory"].as_array_mut().unwrap();
    for slot in pieces.chunks_exact_mut(4) {
        slot[3]["set_name"] = json!("NoblesseOblige");
    }
    pieces.sort_by(|a, b| a["set_name"].as_str().cmp(&b["set_name"].as_str()));
    let a = "GladiatorsFinale";
    let b = "EmblemOfSeveredFate";
    for (mode, count) in [
        (json!({"Set2": a}), 376),
        (json!({"Set4": a}), 16),
        (json!({"Set22": [a, a]}), 16),
        (json!({"Set22": [a, b]}), 80),
    ] {
        q["constraint"] = json!({"set_mode": mode});
        q["algorithm"] = json!("exhaustive");
        q["threads"] = json!(1);
        let reference = execute_json(&q.to_string()).unwrap();
        assert_eq!(reference["matched"], count);
        q["algorithm"] = json!("bounded");
        for n in [1, 3] {
            q["threads"] = json!(n);
            let result = execute_json(&q.to_string()).unwrap();
            assert_eq!(result["covered"], 1024);
            assert_eq!(result["pruned_by_set"], 1024 - count);
            assert_eq!(result["verified"], count);
            assert_eq!(result["rows"], reference["rows"]);
        }
    }
}

#[test]
fn auto_threads_uses_the_set_feasible_count_without_changing_coverage() {
    let mut q = fixture();
    let mut inventory = Vec::new();
    let a = "GladiatorsFinale";
    let b = "EmblemOfSeveredFate";
    // Each slot has one A and nine B pieces. A repeated 2+2 requires four A.
    for slot in 0..5 {
        for j in 0..10 {
            let mut piece = q["inventory"][slot * 4].clone();
            piece["id"] = json!(slot * 10 + j + 1);
            piece["set_name"] = json!(if j == 0 { a } else { b });
            inventory.push(piece);
        }
    }
    q["algorithm"] = json!("bounded");
    q["auto_threads"] = json!(true);
    q["source"] = json!("prop m = Mavuika.em\nresult = m");
    let cores = std::thread::available_parallelism().unwrap().get();
    for (slots, mode, feasible, workers) in [
        (5, json!({"Set4": a}), 46, 1),
        (5, json!({"Set22": [a, a]}), 46, 1),
        (5, json!({"Set22": [a, b]}), 8100, cores.min(4)),
        (4, json!({"Set22": [a, a]}), 1, 1),
        (4, json!({"Set22": [a, b]}), 486, 1),
    ] {
        q["inventory"] = json!(inventory[..slots * 10]);
        q["constraint"] = json!({"set_mode": mode});
        let result = execute_json(&q.to_string()).unwrap();
        let total = 10usize.pow(slots as u32);
        assert_eq!(result["covered"], total);
        assert_eq!(result["pruned_by_set"], total - feasible);
        assert_eq!(result["verified"], feasible);
        assert_eq!(result["threads_used"], workers);
    }
}

#[test]
fn changing_the_last_piece_resets_set_effects_and_moon_claims() {
    let mut q = fixture();
    let moon = "SpinMoonSerenade";
    let mastery = "WanderersTroupe";
    let mut inventory = Vec::new();
    for (slot, set) in [moon, mastery, moon, moon].into_iter().enumerate() {
        let mut piece = q["inventory"][slot * 4].clone();
        piece["set_name"] = json!(set);
        piece["sub_stats"] = json!([]);
        inventory.push(piece);
    }
    // Repeatedly cross the four-piece, two-piece and neither threshold.
    let mut expected = Vec::new();
    for i in 0..12 {
        let mut piece = q["inventory"][16].clone();
        let (set, bonus) = [(moon, 120), (mastery, 80), ("NoblesseOblige", 0)][i % 3];
        piece["id"] = json!(17 + i);
        piece["set_name"] = json!(set);
        piece["sub_stats"] = json!([["ElementalMastery",i]]);
        inventory.push(piece);
        expected.push((bonus + i, 17 + i));
    }
    expected.sort_unstable_by(|a,b| b.cmp(a));
    q["input"]["artifact_config"] = json!({"config_spin_moon_serenade":{"moon_state":2}});
    q["inventory"] = json!(inventory);
    q["source"] = json!("prop m = Mavuika.em\nresult = m");
    q["limit"] = json!(12);
    q["algorithm"] = json!("bounded");
    let report = execute_json(&q.to_string()).unwrap();
    assert_eq!(report["rechecked"], 12);
    for (i, (value, head)) in expected.into_iter().enumerate() {
        assert_eq!(report["rows"][i]["ids"], json!([1,5,9,13,head]));
        assert_eq!(report["rows"][i]["value"], value as f64);
    }
}

#[test]
fn overflowing_effects_keep_the_real_build_and_first_invalid_attribute() {
    let mut q = fixture();
    q["algorithm"] = json!("bounded");
    q["threads"] = json!(1);
    q.as_object_mut().unwrap().remove("source");
    q["goal"] = json!({"kind":"panel","metric":"atk","direction":"desc"});
    let effect = json!({"name":"BaseDmg","config":{"BaseDmg":{"value":1e308}}});
    let attack = json!({"name":"ATKFixed","config":{"ATKFixed":{"value":1e308}}});
    for (buffs, first) in [
        (json!([effect, effect]), 52),
        (json!([effect, effect, attack, attack]), 6),
    ] {
        q["input"]["buffs"] = buffs;
        let error = execute_json(&q.to_string()).unwrap_err();
        assert_eq!(error.stage, "panel");
        assert!(error.field.starts_with("candidate["));
        assert!(error.field.ends_with(&format!("].stats[{first}]")));
        assert_eq!(error.reason, "non-finite attribute");
    }
}
