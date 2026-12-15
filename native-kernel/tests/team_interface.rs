use mona_native::execute_json;
use serde_json::{json, Value};

const SONG:&str=include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json");
const LUNAR:&str=include_str!("../../docs/specs/native-rust-kernel/baseline/team-lunar-input.json");

#[test]
fn expectation_preserves_both_healing_outcomes_with_empty_artifact_slots() {
    let mut request: Value = serde_json::from_str(SONG).unwrap();
    request["operation"]=json!("team_expectation");
    let team=&mut request["team"];
    team["initial_hp"]=json!([0.35,0.25,0.3,0.45]);
    for profile in team["profiles"].as_array_mut().unwrap() {
        profile["artifacts"]=json!([]);
    }
    team["rotation"]["characters"][2]["constellation"]=json!(4);
    team["profiles"][2]["character"]["constellation"]=json!(4);
    team["rotation"]["axis"]["timeline"]=json!([
        {"id":"burst","kind":"action","actor":"healer","action":"burst","timeMs":0},
        {"id":"end","kind":"switch","actor":"carry","timeMs":1500}
    ]);
    let result = execute_json(&request.to_string()).unwrap();
    assert_eq!(result["cancelled"],false);
    let paths = result["paths"].as_array().unwrap();
    assert_eq!(paths.len(),2);
    let raw = |index:usize| paths[index]["report"]["heals"][1]["raw"].as_f64().unwrap();
    assert_eq!(raw(1),2.*raw(0));
    let mut expected=0.;
    for (path,weight) in paths.iter().zip([0.95,0.05]) {
        assert!((path["weight"].as_f64().unwrap()-weight).abs()<1e-12);
        assert_eq!(path["report"]["rolls"].as_array().unwrap().len(),1);
        expected+=weight*path["report"]["damage"].as_f64().unwrap();
    }
    assert!((result["summary"]["damage"].as_f64().unwrap()-expected).abs()<1e-7);
    assert_eq!(result["summary"]["branches"],2);
}

#[test]
fn single_target_score_keeps_the_same_all_target_resource_consumption() {
    let mut request:Value=serde_json::from_str(LUNAR).unwrap();
    request["team"]["rotation"]["freezable"]=json!([true,true]);
    request["team"]["initial_hp"]=json!([0.6,0.9,0.25,0.4]);
    request["team"]["damage_scope"]=json!("all");
    let all=execute_json(&request.to_string()).unwrap();
    request["team"]["damage_scope"]=json!("single");
    let one=execute_json(&request.to_string()).unwrap();
    assert_eq!(all["hits"][0]["health"]["ratios"],request["team"]["initial_hp"]);
    assert_eq!(all["resources"],one["resources"]);
    let rows=all["hits"].as_array().unwrap();
    assert!(rows.iter().any(|h|h["target"]==1));
    let first=rows.iter().filter(|h|h["target"]==0).collect::<Vec<_>>();
    assert_eq!(json!(first),one["hits"]);
    assert!(first.iter().any(|h| h["model"]=="reaction.lunarCrystallize"));
    assert!(one["damage"].as_f64().unwrap()<all["damage"].as_f64().unwrap());
}

#[test]
fn rotation_choices_follow_the_resolved_element() {
    let input: Value=serde_json::from_str(LUNAR).unwrap();
    let result=execute_json(&json!({"operation":"rotation","rotation":input["team"]["rotation"]}).to_string()).unwrap();
    let rows=result["segments"].as_array().unwrap();
    let geo=rows.iter().find(|s|s["element"]=="Geo").unwrap();
    let water=rows.iter().find(|s|s["element"]=="Hydro").unwrap();
    assert_eq!(geo["options"], json!([{"Crystallize":"Pyro"},{"Crystallize":"Hydro"},{"Crystallize":"Cryo"},{"Crystallize":"Electro"}]));
    assert_eq!(water["options"],json!(["Vaporize","ElectroCharged"]));
}
