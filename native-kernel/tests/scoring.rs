use mona_native::{execute_json,execute_json_with_control,SearchControl};
use serde_json::{json,Value};
use std::sync::atomic::{AtomicBool,Ordering};

fn amber()->Value{
    json!({"operation":"curve","input":{"character":{"name":"Amber","level":90,"ascend":false,"constellation":0,"skill1":9,"skill2":9,"skill3":9,"params":{"Amber":{"c6_active":false}}},
    "weapon":{"name":"HuntersBow","level":90,"ascend":false,"refine":1,"params":"NoConfig"},
    "artifacts":[],"buffs":[]},"skill":{"index":0,"config":{"Amber":{"manual_detonation":false}}},"reaction":"normal",
    "options":{"tier":"average","stats":["ATKPercentage","CriticalRate","CriticalDamage","ElementalMastery"],"maxRolls":3}})
}
fn run(request:&Value)->Value {execute_json(&request.to_string()).unwrap()}

#[test]
fn bonus_series_include_all_ten_independent_rolls_and_non_monotone_dsl(){
    let mut q=json!({"operation":"bonus_per_stat","input":amber()["input"],"goal":{"name":"MaxATK","params":"NoConfig"}});
    let out=run(&q);
    assert_eq!(out["hp"],json!([]));
    near(&out["atk_percentage"][9],408.*0.058*10./505.92);
    near(&out["atk"][0],19./505.92);
    q["goal"]=json!({"use_dsl":true,"dsl_source":"prop x = Amber.em\nresult = 10 + select(x>40,select(x<60,5,0),0)"});
    assert_eq!(run(&q)["elemental_mastery"],json!([0.,0.5,0.,0.,0.,0.,0.,0.,0.,0.]));
}
fn near(value:&Value,expect:f64) {assert!((value.as_f64().unwrap()-expect).abs()<1e-8,"{value} != {expect}")}

#[test]
fn empty_build_allocates_each_budget_including_zero(){
    let v=run(&amber());
    assert_eq!(v["evaluations"],35);
    assert_eq!(v["complete"],true);
    near(&v["baseline"],166.6158984);
    for i in 0..=3 {
        let point=&v["points"][i];
        near(&point["panel"]["atk"],505.92+408.*0.04975*i as f64);
        near(&point["damage"],166.6158984+6.684791085*i as f64);
        assert_eq!(point["allocation"]["ATKPercentage"],i);
    }
}
#[test]
fn allocation_order_is_stable_on_ties_and_budget_excess_is_not_truncated(){
    let mut q=amber();
    q["options"]=json!({"tier":"max","stats":["HPFixed","DEFFixed"],"maxRolls":20});
    let v=run(&q);
    assert_eq!(v["evaluations"],231);
    assert_eq!(v["points"][20]["allocation"],json!({"HPFixed":0,"DEFFixed":20}));
    near(&v["points"][20]["panel"]["def"],1061.);
    q["options"]["stats"]=json!(["HPFixed","DEFFixed","ATKFixed","CriticalRate","CriticalDamage","Recharge","ATKPercentage","HPPercentage"]);
    assert_eq!(execute_json(&q.to_string()).unwrap_err().field,"options.stats");
}

#[test]
fn cancel_retains_only_completed_point_allocations(){
    let stop=AtomicBool::new(false);
    let v=execute_json_with_control(&amber().to_string(),&SearchControl{cancelled:&stop, progress:&|p|{
        if p.evaluated>=5 {stop.store(true,Ordering::Release)}
    }}).unwrap();
    assert_eq!(v["cancelled"],true);
    assert_eq!(v["evaluations"],5);
    assert_eq!(v["points"].as_array().unwrap().len(),2);
}
