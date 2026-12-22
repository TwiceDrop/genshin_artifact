use kuutar_core::execute_json;
use serde_json::{json, Value};

fn request(role: &str, weapon: &str, options: Value, target: &str, params: Value) -> Value {
    let mut inventory = Vec::new();
    for (i, (slot, main, amount)) in [
        ("Flower", "HPFixed", 4780.),
        ("Feather", "ATKFixed", 311.),
        ("Sand", "ATKPercentage", 0.466),
        ("Goblet", "ATKPercentage", 0.466),
        ("Head", "CriticalRate", 0.311),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..5 {
            let n = (5 - j) as f64;
            inventory.push(json!({
                "id":5*i+j+1, "slot":slot, "star":5, "level":20,
                "set_name":"GladiatorsFinale", "main_stat":[main,amount],
                "sub_stats":[["ElementalMastery",n*18.],["CriticalDamage",n*0.065],
                    ["Recharge",n*0.05],["HPPercentage",n*0.035]]
            }));
        }
    }
    json!({"operation":"search","input":{
        "character":{"name":role,"level":90,"ascend":false,"constellation":0,
          "skill1":9,"skill2":9,"skill3":9,"params":options},
        "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "artifacts":[],"buffs":[],"artifact_config":{},"enemy":null},
        "goal":{"name":target,"params":params,"use_dsl":false,"dsl_source":""},
        "inventory":inventory,"constraint":{"set_mode":"Any"},
        "algorithm":"bounded","limit":100,"verify":false,"threads":1})
}

fn check(q: &Value, best: f64) -> Value {
    let mut reference = q.clone();
    reference["algorithm"] = json!("exhaustive");
    let exact = execute_json(&reference.to_string()).unwrap();
    let bounded = execute_json(&q.to_string()).unwrap();
    // Independent values recorded with the pre-extension exhaustive scorer.
    assert_eq!(exact["rows"][0]["value"].as_f64(), Some(best));
    assert_eq!(bounded["rows"], exact["rows"]);
    assert_eq!(bounded["covered"], 3125);
    if q.get("goal").is_some() {
        assert!(bounded["pruned_by_rank"].as_u64().unwrap() > 0);
    }
    bounded
}

#[test]
fn mixed_vaporize_and_melt_preserve_top_100() {
    let q = request(
        "Diluc",
        "WasterGreatsword",
        json!("NoConfig"),
        "DilucDefault",
        json!({"DilucDefault":{"melt_rate":0.25,"vaporize_rate":0.5}}),
    );
    check(&q, 58047.4738689409);
}

#[test]
fn adjacent_mastery_can_reverse_rank_and_a_zero_denominator_must_still_fail() {
    let mut q = request(
        "Diluc",
        "WasterGreatsword",
        json!("NoConfig"),
        "DilucDefault",
        json!({"DilucDefault":{"melt_rate":0.,"vaporize_rate":1.}}),
    );
    let x = 169.0000000000003_f64;
    for (i, p) in q["inventory"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        // Flowers 2 and 4 have slightly less mastery but score higher.
        let em = if i >= 5 {
            0.
        } else if i % 2 == 0 {
            x.next_up()
        } else {
            x
        };
        p["sub_stats"] = json!([
            ["ElementalMastery", em],
            ["DEFFixed", i],
            ["HPPercentage", 0.045],
            ["Recharge", 0.11]
        ]);
    }
    let best = check(&q, 28315.182140596273);
    assert_eq!(best["rows"][0]["ids"], json!([2, 6, 11, 16, 21]));

    q["inventory"][4]["sub_stats"][0][1] = json!(-1400.);
    for algorithm in ["exhaustive", "bounded"] {
        q["algorithm"] = json!(algorithm);
        let error = execute_json(&q.to_string()).unwrap_err();
        assert_eq!(error.stage, "hit");
        assert_eq!(error.field, "candidate[5, 6, 11, 16, 21].E1.expectation");
        assert_eq!(error.reason, "non-finite result");
    }
}

#[test]
fn healing_and_shield_keep_their_component_contracts() {
    let mut q = request(
        "Diona",
        "HuntersBow",
        json!({"Diona":{"hp_below_50":false}}),
        "DionaDefault",
        json!({"DionaDefault":{"recharge_demand":1}}),
    );
    check(&q, 3310.48);
    q["goal"] = json!({"kind":"skill","skill":"EShield","branch":"normal","component":"e"});
    check(&q, 7820.746499999999);
    q.as_object_mut().unwrap().remove("goal");
    q["source"] = json!("dmg s=Diona.EShield result=s.n.e+s.n.n+s.n.c");
    check(&q, 7820.746499999999);
}

#[test]
fn split_spread_and_mastery_scaling_preserve_every_row() {
    let q = request(
        "Alhaitham",
        "DullBlade",
        json!({"Alhaitham":{"c2_stack":0,"c4_stack":0,"c6_rate":0}}),
        "AlhaithamDefault",
        json!({"AlhaithamDefault":{"charged_ratio":5,"e_ratio":5,
            "q_ratio":1,"spread_ratio":0.5}}),
    );
    check(&q, 78986.24072418635);
}

#[test]
fn stellar_combo_with_constellation_six_preserves_top_100() {
    let mut q = request(
        "Wriothesley",
        "ApprenticesNotes",
        json!({"Wriothesley":{"talent2_stack":4,"stellar_conduct_state":true}}),
        "WriothesleyStellarConductCombo",
        json!("NoConfig"),
    );
    q["input"]["character"]["constellation"] = json!(6);
    // Includes C6 on infused normals and C1 on the vault after Normal5.
    check(&q, 65858.19391223737);
}

#[test]
fn same_hit_aggravate_keeps_adjacent_ranks_and_zero_weight_errors() {
    let mut q = request(
        "Keqing",
        "DullBlade",
        json!({"Keqing":{"talent2_rate":0}}),
        "KeqingDefault",
        json!({"KeqingDefault":{"aggravate_rate":1.}}),
    );
    // At this adjacent pair the smaller EM wins by two score ULPs.
    let x = 150.0000000000001_f64;
    for (i, piece) in q["inventory"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let em = match i {
            0 | 2 | 4 => x.next_up(),
            1 | 3 => x,
            _ => 0.,
        };
        piece["sub_stats"] = json!([["ElementalMastery", em], ["DEFFixed", i]]);
    }
    let best = check(&q, 12050.309179929238);
    assert_eq!(best["rows"][0]["ids"], json!([2, 6, 11, 16, 21]));

    // A zero reaction weight does not eliminate the eager aggravate hit.
    q["goal"]["params"]["KeqingDefault"]["aggravate_rate"] = json!(0.);
    q["inventory"][4]["sub_stats"][0][1] = json!(-1200.);
    for algorithm in ["exhaustive", "bounded"] {
        q["algorithm"] = json!(algorithm);
        let error = execute_json(&q.to_string()).unwrap_err();
        assert_eq!(error.stage, "hit");
        assert_eq!(error.field, "candidate[5, 6, 11, 16, 21].Q2.expectation");
        assert_eq!(error.reason, "non-finite result");
    }
}
