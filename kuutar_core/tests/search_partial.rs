use kuutar_core::execute_json;
use serde_json::{json, Value};

// Same synthetic Kaeya and Gladiator pieces as interface-audit-7108.
fn request() -> Value {
    let pieces: Vec<_> = ["Flower", "Feather", "Sand", "Goblet", "Head"]
        .into_iter()
        .enumerate()
        .map(|(slot, name)| {
            let stat = match slot {
                0 => json!(["HPFixed", 4780]),
                1 => json!(["ATKFixed", 311]),
                _ => json!(["ATKPercentage", 0.466]),
            };
            json!({"id":slot+1,"slot":name,"set_name":"GladiatorsFinale","level":20,"star":5,
                   "main_stat":stat,"sub_stats":[["Recharge",0.2],["ElementalMastery",20]]})
        })
        .collect();
    json!({"operation":"search","input":{
        "character":{"name":"Kaeya","level":90,"ascend":false,"constellation":0,
        "skill1":9,"skill2":9,"skill3":9,"params":"NoConfig"},
        "weapon":{"name":"DullBlade","level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "artifacts":[],"buffs":[],"artifact_config":null,"enemy":null},
        "goal":{"name":"MaxATK","params":"NoConfig","use_dsl":false,"dsl_source":""},
        "inventory":pieces,"limit":10,"verify":true,"threads":4,"allow_partial":true})
}

fn run(q: &Value) -> Value {
    execute_json(&q.to_string()).unwrap()
}

#[test]
fn ordinary_search_matches_released_naive_and_astar_for_four_one_and_zero_slots() {
    let mut q = request();
    let gear = q["inventory"].as_array().unwrap().clone();
    for algorithm in ["bounded", "exhaustive"] {
        q["algorithm"] = json!(algorithm);
        for (inventory, ids, value) in [
            (&gear[1..], json!([null, 2, 3, 4, 5]), 1362.824),
            (&gear[..1], json!([1, null, null, null, null]), 408.),
            (&gear[..0], json!([null, null, null, null, null]), 408.),
        ] {
            q["inventory"] = json!(inventory);
            let result = run(&q);
            for field in [
                "candidates",
                "covered",
                "evaluated",
                "matched",
                "verified",
                "rechecked",
            ] {
                assert_eq!(result[field], 1, "{algorithm} {field}");
            }
            assert_eq!(result["rows"][0]["ids"], ids);
            assert!((result["rows"][0]["value"].as_f64().unwrap() - value).abs() < 1e-9);
        }
    }
}

#[test]
fn absent_slots_do_not_fill_sets_or_change_the_order_of_identical_builds() {
    let mut q = request();
    let mut spare = q["inventory"][3].clone();
    spare["id"] = json!(14);
    q["inventory"].as_array_mut().unwrap().insert(0, spare);
    q["filter"] = json!({"excluded_ids":[1,3,5]});
    q["constraint"] = json!({"set_mode":{"Set2":"GladiatorsFinale"},"atk_min":950.});
    let reference = run(&q);
    assert_eq!(reference["rows"][0]["ids"], json!([null, 2, null, 4, null]));
    assert_eq!(
        reference["rows"][1]["ids"],
        json!([null, 2, null, 14, null])
    );
    assert_eq!(reference["threads_used"], 2);
    q["algorithm"] = json!("bounded");
    q["inventory"].as_array_mut().unwrap().reverse();
    assert_eq!(run(&q)["rows"], reference["rows"]);
    q["constraint"]["set_mode"] = json!({"Set4":"GladiatorsFinale"});
    assert_eq!(run(&q)["pruned_by_set"], 2);
    q["constraint"] = json!({"atk_min":1000.});
    assert_eq!(run(&q)["matched"], 0);
}

#[test]
fn partial_gear_is_opt_in_and_never_applies_to_panel_or_segmented_objectives() {
    let mut q = request();
    q["inventory"].as_array_mut().unwrap().remove(0);
    q.as_object_mut().unwrap().remove("allow_partial");
    assert_eq!(run(&q)["candidates"], 0);
    q["allow_partial"] = json!(true);
    q["goal"] = json!({"kind":"panel","metric":"atk","direction":"desc"});
    assert_eq!(run(&q)["candidates"], 0);
    q["goal"] = Value::Null;
    q["source"] = json!("state first = {buffs:[]}\nprop a = Kaeya.atk\nresult = a");
    assert_eq!(run(&q)["candidates"], 0);
    q["source"] = json!("prop a = Kaeya.atk\nresult = a");
    assert_eq!(run(&q)["rows"][0]["ids"], json!([null, 2, 3, 4, 5]));
}
