use kuutar_core::execute_json;
use serde_json::{json, Value};

fn request(query: Value) -> Value {
    json!({"operation":"roster","query":query})
}
fn run(query: Value) -> Value {
    execute_json(&request(query).to_string()).unwrap()
}
fn equipment(artifacts: Value) -> Value {
    json!({"character":{"name":"Kaeya","level":1,"constellation":0,"ascend":false},
        "weapon":{"name":"DullBlade","level":1,"refine":1,"ascend":false},"artifacts":artifacts})
}
fn row(panel: &Value, key: &str) -> Value {
    panel
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row[0] == key)
        .unwrap()[1]
        .clone()
}
fn close(value: &Value, expected: f64) {
    assert!(
        (value.as_f64().unwrap() - expected).abs() < 1e-11,
        "{value} != {expected}"
    );
}

#[test]
fn build_totals_keep_the_order_and_in_game_stats_of_each_loadout() {
    let bare = equipment(json!([]));
    let equipped = equipment(json!([{"set_name":"GladiatorsFinale",
        "main_stat":["ATKFixed",311.],"sub_stats":[["CriticalRate",0.035],["Recharge",0.11]]}]));
    let rows = run(json!({"kind":"build_totals","builds":[bare,equipped,bare]}));
    assert_eq!(rows[0], rows[2]);
    close(&rows[0]["critical"], 0.05);
    close(&rows[1]["critical"], 0.085);
    close(&rows[1]["recharge"], 1.11);
    close(&rows[1]["atk"], 18.6984 + 23.245 + 311.);
}

#[test]
fn roster_keeps_unrounded_display_bases_and_labels() {
    let gear = equipment(json!([
        {"set_name":"GladiatorsFinale","main_stat":["HPFixed",4780.],"sub_stats":[["ATKPercentage",0.058]]},
        {"set_name":"GladiatorsFinale","main_stat":["ATKFixed",311.],"sub_stats":[["ATKPercentage",0.105]]}]));
    let panel = run(
        json!({"kind":"panel","equipment":gear,"sources":[["flower","roll 1"],["feather","roll 2"]]}),
    );
    let atk = row(&panel, "atk");
    let base = 18.6984 + 23.245;
    assert_eq!(atk[0], json!(["角色基础攻击", 18.6984]));
    assert_eq!(atk[1], json!(["武器基础攻击", 23.245]));
    assert_eq!(atk[2][0], "roll 1");
    close(&atk[2][1], base * 0.058);
    assert_eq!(atk[3], json!(["feather", 311.]));
    close(&atk[4][1], base * 0.105);
    assert_eq!(atk[5][0], "角斗士的终幕礼2");
    close(&atk[5][1], base * 0.18);
    close(&row(&panel, "hp")[0][1], 975.6164);
    assert_eq!(row(&panel, "critical"), json!([["初始值", 0.05]]));
    assert_eq!(row(&panel, "res_geo"), json!([]));
}

#[test]
fn roster_weapon_caps_and_unconditional_effects_are_separate() {
    let values = run(json!({"kind":"weapons","weapons":[
        {"name":"DullBlade","level":90,"ascend":false},{"name":"DullBlade","level":70,"ascend":true},
        {"name":"TorrentsOfSpring","level":1,"ascend":false}]}));
    assert_eq!(values[0], values[1]);
    close(&values[0]["FIGHT_PROP_BASE_ATTACK"], 185.42616);
    close(&values[2]["FIGHT_PROP_ATTACK_PERCENT"], 0.036);
    let mut gear = equipment(json!([]));
    gear["character"]["name"] = json!("SangonomiyaKokomi");
    let panel = run(json!({"kind":"panel","equipment":gear}));
    assert_eq!(
        row(&panel, "critical"),
        json!([["初始值", 0.05], ["固有天赋", -1.]])
    );
    assert_eq!(row(&panel, "healing_bonus"), json!([["固有天赋", 0.25]]));
}

#[test]
fn roster_compare_and_export_preserve_the_underlying_rolls() {
    let a = json!({"set_name":"GladiatorsFinale","star":5,"level":0,"main_stat":["HPFixed",717],
        "sub_stats":[["CriticalDamage",0.078],["DEFPercentage",0.073],["ATKPercentage",0.058]]});
    let mut b = a.clone();
    b["main_stat"] = json!(["ATKFixed", 47.]);
    let gear = equipment(json!([a, b]));
    let panel = run(json!({"kind":"export","equipment":gear}));
    close(&row(&panel, "critical_damage")[1][1], 2. * 0.0777);
    let compared =
        run(json!({"kind":"compare","equipment":gear,"targets":{"critical_damage":65.6}}));
    assert_eq!(compared["critical_damage"], "65.5");
    let mut invalid = gear;
    invalid["artifacts"][1]["sub_stats"][1] = json!(["CriticalRate", 0.078]);
    let query = json!({"kind":"compare","equipment":invalid,"targets":{"critical":12.8}});
    let failure = execute_json(&request(query).to_string()).unwrap_err();
    assert_eq!(failure.field, "artifacts[1].sub_stats");
}
