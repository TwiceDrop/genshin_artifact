use kuutar_core::execute_json;
use serde_json::{json, Value};

fn request() -> Value {
    let mut inventory = Vec::new();
    for (i, (slot, name, value)) in [
        ("Flower", "HPFixed", 4780.),
        ("Feather", "ATKFixed", 311.),
        ("Sand", "HPPercentage", 0.466),
        ("Goblet", "HydroBonus", 0.466),
        ("Head", "CriticalRate", 0.311),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..5 {
            let x = j as f64;
            let extra = if i == 2 {
                json!(["HPFixed", 750. - 100. * x])
            } else {
                json!(["HPPercentage", 0.12 - 0.02 * x])
            };
            inventory.push(json!({
                "id":5*i+j+1, "slot":slot, "star":5, "level":20,
                "set_name":"EmblemOfSeveredFate", "main_stat":[name,value],
                "sub_stats":[["ElementalMastery",60-8*j], ["Recharge",0.15-0.02*x],
                    ["CriticalDamage",0.3-0.05*x], extra]
            }));
        }
    }
    json!({"operation":"search","input":{
        "character":{"name":"Columbina","level":90,"ascend":false,"constellation":0,
          "skill1":9,"skill2":9,"skill3":9,"params":{"Columbina":{
            "p1_max_hp_stack":true,"p3_active":true,"p2_stacks":0,"lunar_domain_active":true,
            "gravity_type":0,"has_verdant_dew":false,"c2_active":false,"c4_active":false,"c6_active":false}}},
        "weapon":{"name":"NocturnesCurtainCall","level":90,"ascend":false,"refine":1,
          "params":{"NocturnesCurtainCall":{"sacred_wine_uptime":1}}},
        "artifacts":[],"buffs":[],"artifact_config":{},"enemy":null},
        "goal":{"name":"ColumbinaDefault","params":{"ColumbinaDefault":{"recharge_demand":1.8,
          "moonelectro_ratio":1,"moonbloom_ratio":1,"mooncrystallize_ratio":1}}},
        "inventory":inventory,"constraint":{"set_mode":"Any","em_min":200,"recharge_min":1},
        "algorithm":"bounded","limit":10,"verify":false,"threads":1})
}

fn check(q: &Value, pruned: bool) -> Value {
    let mut reference = q.clone();
    reference["algorithm"] = json!("exhaustive");
    let expected = execute_json(&reference.to_string()).unwrap();
    let actual = execute_json(&q.to_string()).unwrap();
    assert_eq!(actual["covered"], 3125);
    assert_eq!(actual["rows"], expected["rows"]);
    assert_eq!(actual["pruned_by_rank"].as_u64().unwrap() > 0, pruned);
    actual["rows"][0].clone()
}

#[test]
fn lunar_and_normal_damage_keep_the_exact_ranking() {
    let mut q = request();
    // Captured from the exhaustive scorer before enabling damage bounds.
    let best = check(&q, true);
    assert_eq!(best["ids"], json!([1, 6, 11, 16, 21]));
    assert_eq!(best["value"].as_f64().unwrap(), 787283.4570807455);

    q.as_object_mut().unwrap().remove("goal");
    q["inventory"][21]["main_stat"] = json!(["HPPercentage", 0.466]);
    q["source"] = json!("dmg a=Columbina.EDmg dmg b=Columbina.QDmg result=a.n.e+2*b.n.c");
    let best = check(&q, true);
    assert_eq!(best["ids"], json!([1, 6, 11, 16, 22]));
    assert_eq!(best["value"].as_f64().unwrap(), 187185.2394793724);
}

#[test]
fn unsafe_graphs_panels_and_verification_keep_full_rank_traversal() {
    let mut q = request();
    q["verify"] = json!(true);
    check(&q, false);
    q["verify"] = json!(false);
    q["goal"]["params"]["ColumbinaDefault"]["moonbloom_ratio"] = json!(-0.5);
    check(&q, false);
    q.as_object_mut().unwrap().remove("goal");
    q["source"] = json!("dmg a=Columbina.EInterferenceBloom prop r=Columbina.recharge result=a.direct_moonbloom.e/r");
    check(&q, false);

    for key in ["CriticalDamage", "ElementalMastery"] {
        let mut q = request();
        q["inventory"][0]["sub_stats"]
            .as_array_mut()
            .unwrap()
            .push(json!([key, -9999]));
        check(&q, false);
    }
}

#[test]
fn eager_overflow_preserves_the_first_candidate_and_source_location() {
    let mut q = request();
    q.as_object_mut().unwrap().remove("goal");
    q["inventory"][21]["main_stat"] = json!(["HPPercentage", 0.466]);
    q["source"] =
        json!("dmg a=Columbina.EInterferenceBloom bad=1e300*1e300 result=a.direct_moonbloom.e");
    let error = execute_json(&q.to_string()).unwrap_err();
    assert_eq!(error.stage, "graph");
    assert_eq!(error.field, "candidate[1, 6, 11, 16, 21].source[1:45]");
    assert_eq!(error.reason, "non-finite result");
}

#[test]
fn equal_rolls_keep_id_ties_and_ordered_pair_bonuses_under_panel_limits() {
    let mut q = request();
    let original = q["inventory"].as_array().unwrap().clone();
    let sets = [
        "EmblemOfSeveredFate",
        "BlizzardStrayer",
        "GladiatorsFinale",
        "Instructor",
        "NoblesseOblige",
    ];
    for mixed in [false, true] {
        let mut inventory = Vec::new();
        for (slot, pieces) in original.chunks_exact(5).enumerate() {
            for index in (0..8).rev() {
                // Distinct ids, identical rolls per slot, descending input.
                let mut item = pieces[0].clone();
                item["id"] = json!(100 * slot + index + 1);
                if mixed {
                    item["set_name"] = json!(sets[(index + slot) % sets.len()]);
                }
                inventory.push(item);
            }
        }
        q["inventory"] = json!(inventory);
        // Base 1 plus five rolls of 0.15. An Emblem pair adds 0.20.
        q["constraint"]["panel_max"] = json!({"recharge": if mixed {1.8} else {2.0}});
        q["algorithm"] = json!("exhaustive");
        q["threads"] = json!(1);
        let exact = execute_json(&q.to_string()).unwrap();
        if mixed {
            assert!(exact["matched"].as_u64().unwrap() < 32768);
        } else {
            assert_eq!(exact["matched"], 32768);
            assert_eq!(exact["rows"][0]["ids"], json!([1, 101, 201, 301, 401]));
            assert_eq!(exact["rows"][9]["ids"], json!([1, 101, 201, 302, 402]));
        }
        q["algorithm"] = json!("bounded");
        for workers in [1, 4] {
            q["threads"] = json!(workers);
            let result = execute_json(&q.to_string()).unwrap();
            assert_eq!(result["rows"], exact["rows"]);
            assert_eq!(result["covered"], 32768);
            let counted: u64 = ["evaluated", "pruned_by_stats", "pruned_by_rank"]
                .map(|key| result[key].as_u64().unwrap())
                .into_iter()
                .sum();
            assert_eq!(counted, 32768);
            assert!(result["pruned_by_rank"].as_u64().unwrap() > 0);
            assert_eq!(result["matched_is_exact"], false);
        }
    }
}
