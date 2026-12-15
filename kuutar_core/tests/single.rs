use kuutar_core::execute_json;
use serde_json::{json, Value};

fn sample(role: &str, build: usize) -> (Value, Value) {
    let samples: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/single.json"
    ))
    .unwrap();
    let case = &samples["cases"][role];
    let mut input = case["input"].clone();
    input["artifacts"] = samples["builds"][build]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| {
            samples["inventory"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["id"] == *id)
                .unwrap()
                .clone()
        })
        .collect();
    (input, case.clone())
}

fn run(request: Value) -> Value {
    execute_json(&request.to_string()).unwrap()
}

fn near(actual: &Value, expected: f64) {
    let actual = actual.as_f64().unwrap();
    assert!(
        (actual - expected).abs() < 1e-8 * expected.abs().max(1.0),
        "{actual} vs {expected}"
    );
}

#[test]
fn replacing_the_sands_changes_the_actual_shield_and_keeps_the_same_set() {
    for (build, (atk, mastery, shield)) in [
        (824.552, 115., 4243.240),
        (679.16, 302., 6182.056),
        (824.552, 115., 4243.240),
    ]
    .into_iter()
    .enumerate()
    {
        let (input, case) = sample("citlali", build % 2);
        let p = run(json!({"operation":"panel","input":input}));
        near(&p["atk"], atk);
        near(&p["elemental_mastery"], mastery);
        near(&p["hp"], 16414.);
        let hit = run(json!({"operation":"hit","input":input,"skill":case["skill"]}));
        near(&hit["normal"]["expectation"], shield);
        near(&hit["detail"]["fixed"], 3050.92);
        assert_eq!(hit["kind"], "shield");
    }
}

#[test]
fn dsl_and_hit_use_the_same_element_enemy_flat_and_scaling() {
    for role in ["citlali", "amber"] {
        for build in 0..2 {
            let (base, case) = sample(role, build);
            for key in ["default", "enemy", "multiplier"] {
                let mut input = base.clone();
                let expected = if key == "default" {
                    &case["expected"]
                } else {
                    let Some(variant) = case["variations"].get(key) else {
                        continue;
                    };
                    input
                        .as_object_mut()
                        .unwrap()
                        .extend(variant["override"].as_object().unwrap().clone());
                    variant
                };
                let hit = run(json!({"operation":"hit","input":input,"skill":case["skill"]}));
                near(
                    &hit["normal"]["expectation"],
                    expected["expectation"][build].as_f64().unwrap(),
                );
                let score = expected.get("score").unwrap_or(&expected["expectation"])[build]
                    .as_f64()
                    .unwrap();
                for source in [case.get("source"), case.get("state_source")]
                    .into_iter()
                    .flatten()
                {
                    let result = run(json!({"operation":"dsl","input":input,"source":source}));
                    near(&result["result"], score);
                }
                if key == "multiplier" {
                    near(&hit["detail"]["multiplier"], 1.5);
                    near(&hit["detail"]["fixed"], 500.);
                    near(&hit["detail"]["bonus"], 0.2);
                }
            }
        }
    }
}

#[test]
fn gains_and_search_recompute_every_candidate_including_mastery_and_custom_enemies() {
    let sample_set: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/single.json"
    ))
    .unwrap();
    for (role, stat, step, gain) in [
        ("citlali", "ElementalMastery", 23., "elemental_mastery"),
        ("amber", "ATKPercentage", 0.058, "atk_percentage"),
    ] {
        for variant in ["default", "multiplier", "enemy"] {
            let (mut input, case) = sample(role, 0);
            let expected = if variant == "default" {
                &case["expected"]
            } else {
                let Some(v) = case["variations"].get(variant) else {
                    continue;
                };
                input
                    .as_object_mut()
                    .unwrap()
                    .extend(v["override"].as_object().unwrap().clone());
                v
            };
            let scores = expected.get("score").unwrap_or(&expected["expectation"]);
            let response = run(
                json!({"operation":"search","input":input,"inventory":sample_set["inventory"],
                "source":case["source"],"limit":2,"verify":true}),
            );
            assert_eq!(response["complete"], true);
            assert_eq!(response["evaluated"], 2);
            for i in 0..2 {
                let row = &response["rows"][i];
                assert_eq!(row["ids"][2], case["expected"]["ranked_sands"][i]);
                let build = usize::from(row["ids"][2] == 6);
                near(&row["value"], scores[build].as_f64().unwrap());
                input["artifacts"] = sample(role, build).0["artifacts"].clone();
                let gains = run(
                    json!({"operation":"gain","input":input,"source":case["source"],
                    "stat":stat,"step":step,"count":1}),
                );
                near(
                    &gains["points"][0]["relative"],
                    expected["gain"][gain][build].as_f64().unwrap(),
                );
                if role == "citlali" {
                    near(&gains["points"][0]["delta"], 238.464);
                }
            }
        }
    }
}

#[test]
fn extra_mastery_follows_the_source_and_cannot_be_reused_as_convertible_mastery() {
    let (mut input, _) = sample("amber", 0);
    input["buffs"] = json!([
        {"name":"NahidaTalent1","config":{"NahidaTalent1":{"max_em":900}},"source":"Nahida","recipient":"Amber"},
        {"name":"CitlaliTalent1","config":{"CitlaliTalent1":{"has_c2":true,"rate":0.5}},"source":"Citlali"},
        {"name":"ElementalMastery","config":{"ElementalMastery":{"value":333}},"recipient":"Kaeya"},
        {"name":"invalidDisabled","config":"NoConfig","lock":true}
    ]);
    let panel = run(json!({"operation":"panel","input":input}));
    near(&panel["elemental_mastery_convertible"], 125.);
    near(&panel["elemental_mastery_extra"], 225.);
    near(&panel["elemental_mastery"], 350.);
    assert!(panel["sources"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["source"] == "Nahida"
            && s["stat"] == "ElementalMasteryExtra"
            && s["amount"] == 225.));
    let result = run(json!({"operation":"dsl","input":input,"source":
        "prop a = Amber.em\nprop b = Amber.em_all\nresult = b-a\nprint(a,b)"}));
    assert_eq!(result["output"], json!([125., 350.]));
    near(&result["result"], 225.);
}

#[test]
fn incomplete_rules_do_not_pass_as_zero_damage_or_a_zero_score() {
    let (mut input, case) = sample("citlali", 0);
    for (line, reason) in [
        ("dmg h = Citlali.EShield\nresult = h.melt.e", "EShield"),
        ("result = 1 / 0", "non-finite"),
        ("result = missing", "missing"),
    ] {
        let error =
            execute_json(&json!({"operation":"dsl","input":input,"source":line}).to_string())
                .unwrap_err();
        assert_eq!(error.stage, "dsl");
        assert!(error.field.contains("source["));
        assert!(error.reason.contains(reason), "{error}");
    }
    input["artifacts"][0]["set_name"] = json!("UnknownSet");
    let error =
        execute_json(&json!({"operation":"hit","input":input,"skill":case["skill"]}).to_string())
            .unwrap_err();
    assert!(error.field.contains("set_name"));
    input["character"]["name"] = json!("UnknownCharacter");
    let error = execute_json(&json!({"operation":"panel","input":input}).to_string()).unwrap_err();
    assert_eq!(error.field, "character.name");
}
