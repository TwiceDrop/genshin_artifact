use kuutar_core::{execute_json, execute_json_with_control, SearchControl};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};

fn amber() -> Value {
    json!({"operation":"curve","input":{"character":{"name":"Amber","level":90,"ascend":false,"constellation":0,"skill1":9,"skill2":9,"skill3":9,"params":{"Amber":{"c6_active":false}}},
    "weapon":{"name":"HuntersBow","level":90,"ascend":false,"refine":1,"params":"NoConfig"},
    "artifacts":[],"buffs":[]},"skill":{"index":0,"config":{"Amber":{"manual_detonation":false}}},"reaction":"normal",
    "options":{"tier":"average","stats":["ATKPercentage","CriticalRate","CriticalDamage","ElementalMastery"],"maxRolls":3}})
}
fn run(request: &Value) -> Value {
    execute_json(&request.to_string()).unwrap()
}

#[test]
fn build_previews_keep_order_recompute_stats_and_expose_per_row_errors() {
    let a = amber();
    let feather = json!({"id":1,"slot":"Feather","level":20,"set_name":"GladiatorsFinale","star":5,
        "main_stat":["ATKFixed",311.],"sub_stats":[["Recharge",0.2]]});
    let q = json!({"operation":"build_previews","input":a["input"],"skill":a["skill"],
        "builds":[[],[feather,feather],[feather],[]]});
    let rows = run(&q);
    assert_eq!(rows.as_array().unwrap().len(), 4);
    assert_eq!(rows[0], rows[3]);
    assert_eq!(rows[1]["error"]["field"], "builds[1].artifacts[1].id");
    let values = &rows[2];
    near(&values["recharge"], 1.2);
    near(
        &values["results"][0]["normal"]["expectation"],
        166.6158984 * 816.92 / 505.92,
    );
    assert_eq!(
        values["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["key"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["atk", "critical", "critical_damage"]
    );
    near(&values["attributes"][0]["value"], 816.92);
    assert_eq!(values["attributes"][2]["percent"], true);
    let stop = AtomicBool::new(true);
    let cancelled = execute_json_with_control(
        &q.to_string(),
        &SearchControl {
            cancelled: &stop,
            progress: &|_| {},
        },
    )
    .unwrap_err();
    assert_eq!(cancelled.field, "builds[0]");
}

#[test]
fn bonus_series_include_all_ten_independent_rolls_and_non_monotone_dsl() {
    let mut q = json!({"operation":"bonus_per_stat","input":amber()["input"],"goal":{"name":"MaxATK","params":"NoConfig"}});
    let out = run(&q);
    assert_eq!(out["hp"], json!([]));
    near(&out["atk_percentage"][9], 408. * 0.058 * 10. / 505.92);
    near(&out["atk"][0], 19. / 505.92);
    q["goal"] = json!({"use_dsl":true,"dsl_source":"prop x = Amber.em\nresult = 10 + select(x>40,select(x<60,5,0),0)"});
    assert_eq!(
        run(&q)["elemental_mastery"],
        json!([0., 0.5, 0., 0., 0., 0., 0., 0., 0., 0.])
    );
}
fn near(value: &Value, expect: f64) {
    assert!(
        (value.as_f64().unwrap() - expect).abs() < 1e-8,
        "{value} != {expect}"
    )
}

// Six maximum EM rolls display as 140 per piece. With the main stats fixed,
// each piece must contribute exactly one fifth of a 700 EM objective.
fn full_mastery() -> Value {
    let mut input = amber()["input"].clone();
    input["artifacts"]=Value::Array(["Flower","Feather","Sand","Goblet","Head"].iter().enumerate().map(|(i,slot)|{
        let main=match i{0=>json!(["HPFixed",4780]),1=>json!(["ATKFixed",311]),_=>json!(["ATKPercentage",0.466])};
        json!({"id":i+1,"slot":slot,"star":5,"level":20,"set_name":"GladiatorsFinale","main_stat":main,
            "sub_stats":[["ElementalMastery",140],["CriticalRate",0.039],["Recharge",0.065],["DEFFixed",23]]})
    }).collect());
    json!({"operation":"dynamic_score","basis":"A","input":input,
        "objective":{"kind":"dsl","source":"prop x = Amber.em\nresult = x"},"sets":["GladiatorsFinale"],
        "search":{"starts":1,"passes":12,"finalists":1}})
}

#[test]
fn attribution_scores_each_legal_piece_once_and_compares_replacements() {
    let mut q = full_mastery();
    let out = run(&q);
    for (key, expected) in [
        ("qualityTotal", 350.),
        ("score", 350.),
        ("baselineDamage", 0.),
        ("referenceDamage", 700.),
        ("currentDamage", 700.),
    ] {
        near(&out[key], expected)
    }
    near(&out["attribution"]["residual"], 0.);
    let rows = out["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 5);
    for row in rows {
        near(&row["shapleyDamage"], 140.);
        near(&row["score"], 70.);
        near(&row["shapleyPoints"], 70.);
        near(&row["baseline"], 560.);
    }
    let mut other = q["input"]["artifacts"][0].clone();
    other["id"] = json!(11);
    other["sub_stats"][0][1] = json!(117);
    q["candidates"] = json!([other]);
    let row = &run(&q)["rows"][0];
    assert_eq!(row["id"], 11);
    near(&row["gain"], -23.);
    near(&row["score"], 338.5);
}

#[test]
fn dynamic_score_keeps_undefined_scores_violations_and_cancellation_distinct() {
    let mut q = full_mastery();
    q["objective"]["source"] = json!("result = 0");
    let flat = run(&q);
    assert_eq!(flat["qualityTotal"], Value::Null);
    assert_eq!(flat["score"], Value::Null);
    assert_eq!(flat["referenceFeasible"], true);
    q["basis"] = json!("B");
    q["constraints"] = json!({"recharge_min":12.});
    let infeasible = run(&q);
    assert_eq!(infeasible["referenceFeasible"], false);
    assert_eq!(infeasible["score"], Value::Null);
    let stop = AtomicBool::new(false);
    let cancelled = execute_json_with_control(
        &q.to_string(),
        &SearchControl {
            cancelled: &stop,
            progress: &|_| stop.store(true, Ordering::Release),
        },
    )
    .unwrap();
    assert_eq!(cancelled["cancelled"], true);
    assert!(cancelled.get("score").is_none());
    q["input"]["artifacts"][1]["sub_stats"][0][1] = json!(999);
    let error = execute_json(&q.to_string()).unwrap_err();
    assert_eq!(
        (error.stage, error.field.as_str()),
        ("input", "artifacts.Feather")
    );
}

#[test]
fn empty_build_allocates_each_budget_including_zero() {
    let v = run(&amber());
    assert_eq!(v["evaluations"], 35);
    assert_eq!(v["complete"], true);
    near(&v["baseline"], 166.6158984);
    for i in 0..=3 {
        let point = &v["points"][i];
        near(&point["panel"]["atk"], 505.92 + 408. * 0.04975 * i as f64);
        near(&point["damage"], 166.6158984 + 6.684791085 * i as f64);
        assert_eq!(point["allocation"]["ATKPercentage"], i);
    }
}
#[test]
fn allocation_order_is_stable_on_ties_and_budget_excess_is_not_truncated() {
    let mut q = amber();
    q["options"] = json!({"tier":"max","stats":["HPFixed","DEFFixed"],"maxRolls":20});
    let v = run(&q);
    assert_eq!(v["evaluations"], 231);
    assert_eq!(
        v["points"][20]["allocation"],
        json!({"HPFixed":0,"DEFFixed":20})
    );
    near(&v["points"][20]["panel"]["def"], 1061.);
    q["options"]["stats"] = json!([
        "HPFixed",
        "DEFFixed",
        "ATKFixed",
        "CriticalRate",
        "CriticalDamage",
        "Recharge",
        "ATKPercentage",
        "HPPercentage"
    ]);
    assert_eq!(
        execute_json(&q.to_string()).unwrap_err().field,
        "options.stats"
    );
}

#[test]
fn cancel_retains_only_completed_point_allocations() {
    let stop = AtomicBool::new(false);
    let v = execute_json_with_control(
        &amber().to_string(),
        &SearchControl {
            cancelled: &stop,
            progress: &|p| {
                if p.evaluated >= 5 {
                    stop.store(true, Ordering::Release)
                }
            },
        },
    )
    .unwrap();
    assert_eq!(v["cancelled"], true);
    assert_eq!(v["evaluations"], 5);
    assert_eq!(v["points"].as_array().unwrap().len(), 2);
}
