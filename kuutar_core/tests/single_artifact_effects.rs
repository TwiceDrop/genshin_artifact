use kuutar_core::execute_json;
use serde_json::{json, Value};

fn run(request: &Value) -> Value {
    execute_json(&request.to_string()).unwrap()
}

fn search(name: &str, weapon: &str, params: Value, set: &str) -> Value {
    let mut sample: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/team-stellar-swirl-input.json"
    ))
    .unwrap();
    let gear = sample["team"]["profiles"][3]["artifacts"]
        .as_array_mut()
        .unwrap();
    for item in &mut gear[..4] {
        item["set_name"] = json!(set);
    }
    gear[4]["set_name"] = json!("Scholar");
    json!({"operation":"search","algorithm":"bounded","limit":1,"verify":true,
        "goal":{"name":format!("{name}Default"),"params":"NoConfig"},"inventory":gear,
        "input":{"character":{"name":name,"level":90,"ascend":false,"constellation":0,
            "skill1":8,"skill2":8,"skill3":8,"params":{(name):params}},
            "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,"params":"NoConfig"},
            "artifacts":[],"buffs":[],"enemy":{"level":90,"electro_res":0.1}}})
}

fn score(request: &Value) -> f64 {
    run(request)["rows"][0]["value"].as_f64().unwrap()
}

#[test]
fn electro_wearers_do_not_get_automatic_swirl_shred() {
    for (name, params) in [
        (
            "Mitya",
            json!({"core_mode":2,"beacons":2,"crit_stacks":0,
            "on_field":true,"polestar":false,"field_hits":0}),
        ),
        (
            "YaeMiko",
            json!({"sakura_level":3,"stellar_conduct_state":false}),
        ),
    ] {
        let mut request = search(name, "ApprenticesNotes", params, "ViridescentVenerer");
        if name == "YaeMiko" {
            request["goal"]["params"] = json!({"YaeMikoDefault":{"recharge_requirement":1,
                "combo":0,"aggravate_rate":1,"hyperbloom_rate":0}});
        }
        let mut support = json!({"operation":"support","character":name,"sources":[],
            "buffs":[{"name":"ATKPercentage","source_character":"Venti"}],
            "artifact_effect_mode":"auto",
            "artifact_config":{"config_viridescent_venerer":{"element":"Electro","rate":1}}});
        request["input"]["artifact_config"] = run(&support)["effectiveArtifactConfig"].take();
        let automatic = score(&request);
        support["artifact_effect_mode"] = json!("custom");
        request["input"]["artifact_config"] = run(&support)["effectiveArtifactConfig"].take();
        let manual = score(&request);
        request["inventory"][3]["set_name"] = json!("Instructor");
        let three = score(&request);
        assert_eq!(automatic, three, "{name}");
        // A manually declared 40% reduction changes 10% resistance to -30%.
        assert!((manual / three - 1.15 / 0.9).abs() < 1e-10, "{name}");
    }
}

#[test]
fn anastasya_gets_one_furnace_bonus_even_with_a_teammate_wearing_it() {
    for radiance in [1, 2] {
        let mut request = search(
            "Anastasya",
            "HuntersBow",
            json!({"protection":2,"radiance":radiance,"honors":1,"burst_active":true}),
            "HeartOfTheFurnace",
        );
        let support = run(
            &json!({"operation":"support","character":"Anastasya","sources":[],
            "buffs":[],"artifact_effect_mode":"auto"}),
        );
        request["input"]["artifact_config"] = support["effectiveArtifactConfig"].clone();
        let own = score(&request);
        request["input"]["buffs"] = json!([{"name":"HeartOfTheFurnace4",
            "config":{"HeartOfTheFurnace4":{"rate":1}}}]);
        assert_eq!(score(&request), own);
        request["inventory"][3]["set_name"] = json!("Instructor");
        let teammate = score(&request);
        // Only the wearer gains the additional 12% ATK.
        assert!(own > teammate);
        request["input"]["buffs"] = json!([]);
        assert!(teammate > score(&request));
    }
}
