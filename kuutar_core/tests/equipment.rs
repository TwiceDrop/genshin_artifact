use kuutar_core::execute_json;
use serde_json::{json, Value};

fn build(set: &str, count: usize) -> Value {
    let samples: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/single.json"
    ))
    .unwrap();
    let mut input = samples["cases"]["amber"]["input"].clone();
    input["artifacts"] = samples["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .take(count)
        .map(|a| {
            let mut item = a.clone();
            item["set_name"] = json!(set);
            item
        })
        .collect();
    input
}

fn panel(input: &Value) -> Value {
    execute_json(&json!({"operation":"panel","input":input}).to_string()).unwrap()
}

fn hit(input: &Value, index: usize) -> Value {
    execute_json(
        &json!({"operation":"hit","input":input,"skill":{"index":index,"config":"NoConfig"}})
            .to_string(),
    )
    .unwrap()
}

fn near(value: &Value, expected: f64) {
    let actual = value.as_f64().unwrap();
    assert!(
        (actual - expected).abs() < 1e-8 * expected.abs().max(1.),
        "{actual} != {expected}"
    );
}

#[test]
fn incomplete_full_and_five_piece_sets_count_each_threshold_once() {
    for size in 1..=5 {
        let baseline = panel(&build("Empty", size));
        let mut input = build("NymphsDream", size);
        input["artifact_config"] = json!({});
        let current = panel(&input);
        let atk = baseline["atk"].as_f64().unwrap();
        near(
            &current["bonus_hydro"],
            if size < 2 {
                0.
            } else if size < 4 {
                0.15
            } else {
                0.3
            },
        );
        near(
            &current["atk"],
            if size < 4 { atk } else { atk + 408. * 0.25 },
        );
        input["artifact_config"] = Value::Null;
        near(&panel(&input)["atk"], atk);
    }
}

#[test]
fn set_effects_follow_the_weapon_and_the_selected_hit() {
    let wanderer = build("WanderersTroupe", 4);
    near(&hit(&wanderer, 0)["detail"]["bonus"], 0.);
    near(&hit(&wanderer, 5)["detail"]["bonus"], 0.35);
    near(
        &hit(&build("GladiatorsFinale", 4), 0)["detail"]["bonus"],
        0.,
    );
    let mut echoes = build("EchoesOfAnOffering", 4);
    echoes["artifact_config"] = json!({"config_echoes_of_an_offering":{"rate":0.5}});
    echoes["buffs"] = json!([{"name":"IndependentDamageMultiplier","config":{"IndependentDamageMultiplier":{"p":150}}}]);
    let atk = panel(&echoes)["atk"].as_f64().unwrap();
    near(
        &hit(&echoes, 0)["normal"]["non_critical"],
        atk * (0.714 + 0.7 * 0.5) * 1.5 * 0.45,
    );
    let mut wrong = build("GoldenTroupe", 4);
    wrong["artifact_config"] = json!({"config_golden_troupe":{"stack":1}});
    let err = execute_json(&json!({"operation":"panel","input":wrong}).to_string()).unwrap_err();
    assert_eq!(err.field, "artifact_config.config_golden_troupe.stack");
}

#[test]
fn mastery_converts_to_recharge_before_emblem_in_every_entry() {
    let mut input = build("EmblemOfSeveredFate", 5);
    input["character"]["name"] = json!("Kaeya");
    input["character"]["params"] = json!("NoConfig");
    input["weapon"]["name"] = json!("XiphosMoonlight");
    input["weapon"]["params"] = json!({"XiphosMoonlight":{"rate":1}});
    // Three fixed pieces and either a fourth piece or an identical off-set sand.
    input["artifacts"][4]["set_name"] = json!("Empty");
    let mut inventory = input["artifacts"].clone();
    let mut other = inventory[2].clone();
    other["set_name"] = json!("Empty");
    other["id"] = json!(6);
    inventory.as_array_mut().unwrap().push(other);
    let recharge = 1. + 0.267 + 0.20 + 165. * 0.00036;
    let atk = (223. + 510.) * (1. + 0.466) + 311.;
    let scaled = atk * 1.3968 * 0.45 * (1. + 0.361 * 0.5);
    let expected = scaled * (1. + 0.466 + 0.25 * recharge);
    let source = "dmg h = Kaeya.Q1\nresult = h.normal.e";
    near(&panel(&input)["recharge"], recharge);
    near(&hit(&input, 11)["normal"]["expectation"], expected);
    let dsl = execute_json(&json!({"operation":"dsl","input":input,"source":source}).to_string())
        .unwrap();
    near(&dsl["result"], expected);
    let search = execute_json(
        &json!({"operation":"search","input":input,"source":source,
        "inventory":inventory,"limit":2,"verify":true})
        .to_string(),
    )
    .unwrap();
    near(&search["rows"][0]["value"], expected);
    near(&search["rows"][1]["value"], scaled * 1.466);
    assert_eq!(search["rows"][0]["ids"][2], 3);
    let gains = execute_json(
        &json!({"operation":"gain","input":input,"source":source,
        "stat":"ElementalMastery","step":23,"count":1})
        .to_string(),
    )
    .unwrap();
    near(&gains["points"][0]["delta"], scaled * 0.25 * 23. * 0.00036);
}

#[test]
fn independent_coverage_requires_explicit_overlap() {
    let mut input = build("Empty", 0);
    input["character"]["name"] = json!("Citlali");
    input["character"]["params"] = json!({"Citlali":{"talent1_rate":0,"c6_stack":0}});
    input["weapon"]["name"] = json!("ReliquaryOfTruth");
    input["weapon"]["params"] = json!({"ReliquaryOfTruth":{"false_secret_active":true,
        "true_moon_active":true,"skill_rate":0.6,"lunar_rate":0.7,"overlap_rate":-1}});
    let error = execute_json(&json!({"operation":"panel","input":input}).to_string()).unwrap_err();
    assert_eq!(error.field, "weapon.params.ReliquaryOfTruth.overlap_rate");
    input["weapon"]["params"]["ReliquaryOfTruth"]["overlap_rate"] = json!(0.4);
    near(
        &panel(&input)["elemental_mastery"],
        115. + 80. * (0.6 + 0.4 * 0.5),
    );
}

fn compare_reference(kind: &str, expected_rows: usize) {
    let file = format!(
        "{}/../.cache/test/native-equipment/{kind}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    assert_eq!(rows.len(), expected_rows);
    let mut diff = Vec::new();
    for row in rows {
        let input = &row["input"];
        let label = row["label"].as_str().unwrap();
        let mut compare = |field: &str, actual: &Value, want: &Value| {
            let expected = want
                .as_f64()
                .unwrap_or_else(|| panic!("{label} {field}: reference is {want}"));
            let value = actual
                .as_f64()
                .unwrap_or_else(|| panic!("{label} {field}: actual is {actual}"));
            if (value - expected).abs() > 1e-8 * expected.abs().max(1.) {
                diff.push(format!("{label} {field}: {value:.7} != {expected:.7}"));
            }
        };
        let p = panel(input);
        assert_eq!(row["values"].as_object().unwrap().len(), 17);
        for (key, value) in row["values"].as_object().unwrap() {
            compare(key, &p[key], value);
        }
        for sample in row["hits"].as_array().unwrap() {
            let index = sample["skill"]["index"].as_u64().unwrap() as usize;
            let actual = hit(input, index);
            for k in ["critical", "non_critical", "expectation"] {
                compare(
                    &format!("#{index} {k}"),
                    &actual["normal"][k],
                    &sample["normal"][k],
                );
            }
        }
    }
    assert!(
        diff.is_empty(),
        "{} differences\n{}",
        diff.len(),
        diff.join("\n")
    );
}

#[test]
#[ignore = "generate with node beta-tools/native-baseline/equipment-reference.mjs sets"]
fn set_reference() {
    compare_reference("sets", 353);
}

#[test]
#[ignore = "generate with node beta-tools/native-baseline/equipment-reference.mjs weapons"]
fn weapon_reference() {
    compare_reference("weapons", 1291);
}
