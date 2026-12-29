use kuutar_core::execute_json;
use serde_json::{json, Value};

fn request(buffs: Value) -> Value {
    let sample: Value = serde_json::from_str(include_str!("../examples/citlali.json")).unwrap();
    let mut input = sample["input"].clone();
    input["buffs"] = buffs;
    input["artifacts"] = json!([]);
    json!({"operation":"panel","input":input})
}

fn amount(result: &Value, stat: &str, source: &str) -> f64 {
    result["sources"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["source"] == source && r["stat"] == stat)
        .map(|r| r["amount"].as_f64().unwrap())
        .sum()
}

#[test]
fn old_honors_keep_the_non_cryo_recipients_mastery() {
    let mut body = request(json!([{"name":"AnastasyaHonors","config":{"AnastasyaHonors":{
        "honors":1.5, "c1":true, "c4":true
    }}}]));
    body["input"]["character"] = json!({"name":"Amber","level":90,"ascend":false,"constellation":0,
        "skill1":9,"skill2":9,"skill3":9,"params":{"Amber":{"c6_active":false}}});
    body["input"]["weapon"] = json!({"name":"HuntersBow","level":90,"ascend":false,"refine":1,"params":"NoConfig"});
    let result = execute_json(&body.to_string()).unwrap();
    assert_eq!(amount(&result, "ATKPercentage", "AnastasyaHonors"), 0.);
    assert!((amount(&result, "ElementalMastery", "AnastasyaHonors") - 117.).abs() < 1e-10);
}

#[test]
fn honors_from_mixed_sources_give_both_bonuses_to_a_cryo_recipient() {
    let body = request(json!([{"name":"AnastasyaHonors","config":{"AnastasyaHonors":{
        "cryo_honors":1, "non_cryo_honors":1, "c1":true, "c4":false
    }}}]));
    let result = execute_json(&body.to_string()).unwrap();
    assert_eq!(amount(&result, "CriticalDamage", "AnastasyaHonors"), 0.24);
    assert_eq!(amount(&result, "ATKPercentage", "AnastasyaHonors"), 0.15);
    assert_eq!(amount(&result, "ElementalMastery", "AnastasyaHonors"), 60.);
}

#[test]
fn external_levels_are_one_based_and_element_selection_is_not_a_stack_count() {
    let body = request(json!([
        {"name":"BennettQ","config":{"BennettQ":{"base_atk":850,"skill3":10,"c1":true}}},
        {"name":"XilonenE","config":{"XilonenE":{"elements":["Cryo","Cryo","Electro"],"skill_level":8}}},
        {"name":"CitlaliTalent1","config":{"CitlaliTalent1":{"has_c2":true}},"source":"own"},
        {"name":"AnastasyaHonors","config":{"AnastasyaHonors":{"honors":2,"c1":true,"c4":true}}},
        {"name":"AnastasyaHonors","config":"NoConfig"}
    ]));
    let result = execute_json(&body.to_string()).unwrap();
    assert!((amount(&result, "ATKFixed", "BennettQ") - 1026.8).abs() < 1e-10);
    assert_eq!(amount(&result, "ResMinusCryo", "XilonenE"), 0.30);
    assert_eq!(amount(&result, "ResMinusPyro", "XilonenE"), 0.);
    assert_eq!(amount(&result, "ElementalMastery", "own"), 0.);
    assert!((amount(&result, "CriticalDamage", "AnastasyaHonors") - 0.312).abs() < 1e-10);
    assert!((amount(&result, "ATKPercentage", "AnastasyaHonors") - 0.39).abs() < 1e-10);
}

#[test]
fn first_impossible_effect_names_the_source_and_the_field() {
    for (b, reason) in [
        (
            json!({"name":"BennettQ","config":{"BennettQ":{"skill3":0}}}),
            "skill3",
        ),
        (
            json!({"name":"LinneaC1","config":{"LinneaC1":{"hit_mode":1}}}),
            "LinneaC1",
        ),
        (
            json!({"name":"XilonenE","config":{"XilonenE":{"elements":["Wrong"]}}}),
            "elements",
        ),
    ] {
        let error = execute_json(&request(json!([b])).to_string()).unwrap_err();
        assert!(
            error.field.contains("buffs[0]") && error.field.contains(reason),
            "{error}"
        );
    }
}

#[test]
fn every_editor_buff_has_a_native_route_and_durin_requires_an_element() {
    let book: Value = serde_json::from_str(include_str!("../src/effects.json")).unwrap();
    let mut errors = vec![];
    for name in book.as_object().unwrap().keys() {
        let mut query = request(json!([{"name":name,"config":"NoConfig"}]));
        if matches!(name.as_str(), "DurinC2" | "DurinTalent2") {
            let error = execute_json(&query.to_string()).unwrap_err();
            assert!(error.reason.contains("另一元素"));
            query["input"]["buffs"][0]["config"] = json!({(name):{"reaction_element":1}});
        }
        if let Err(e) = execute_json(&query.to_string()) {
            errors.push(format!("{name}: {e}"));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    assert_eq!(book.as_object().unwrap().len(), 294);
}
