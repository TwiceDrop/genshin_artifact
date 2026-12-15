use kuutar_core::execute_json;
use serde_json::{json, Value};

const SAMPLE: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-stellar-swirl-input.json");
const SET: &str = "ViridescentVenerer";

fn close(actual: &Value, expected: f64) {
    assert!(
        (actual.as_f64().unwrap() - expected).abs() < 1e-10 * expected.abs().max(1.),
        "{actual} != {expected}"
    );
}

// Change just one piece, then restore the original candidate on the same axis.
fn swap_fourth(owner: usize) -> Value {
    let input: Value = serde_json::from_str(SAMPLE).unwrap();
    let team = &input["team"];
    let mut inventory = Vec::new();
    let mut ids = Vec::new();
    for (role, profile) in team["profiles"].as_array().unwrap().iter().enumerate() {
        let mut gear = profile["artifacts"].as_array().unwrap().clone();
        if role == owner {
            for piece in &mut gear[..3] {
                piece["set_name"] = json!(SET);
            }
        }
        ids.push(gear.iter().map(|p| p["id"].clone()).collect::<Vec<_>>());
        inventory.extend(gear);
    }
    let mut fourth = team["profiles"][owner]["artifacts"][3].clone();
    fourth["set_name"] = json!(SET);
    fourth["id"] = json!(1000);
    let mut four = ids.clone();
    four[owner][3] = fourth["id"].clone();
    inventory.push(fourth);
    let request = json!({"operation":"joint_batch","team":team,"inventory":inventory,
        "candidates":[ids,four,ids],"verify":true,"detail":true});
    let result = execute_json(&request.to_string()).unwrap();
    assert_eq!(result["verified"], 3);
    assert_eq!(result["rows"][0], result["rows"][2]);
    result
}

fn normal<'a>(result: &'a Value, row: usize, role: usize, tick: u64, model: &str) -> &'a Value {
    let hit = result["rows"][row]["paths"][0]["report"]["hits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["role"] == role && h["at"]["time"] == tick && h["model"] == model)
        .unwrap();
    &hit["damage"]["non_critical"]
}

#[test]
fn faruzan_bonus_follows_the_contributor_and_cryo_shred_follows_the_target() {
    let result = swap_fourth(3);
    // C0, level 90. Odette and Vesna supply the two base bonuses. On the
    // all-normal branch Odette ranks first (60%) and Faruzan second (30%).
    let base = 1446.8535 * 0.75 * (1. + 0.109032021 + 0.11903794) * 0.9;
    let mastery = 6. * 100. / 2100.;
    for (row, bonus, cryo_res) in [(0, 0., 0.9), (1, 0.2, 1.15)] {
        close(
            normal(&result, row, 3, 6850, "reaction.stellarSwirl"),
            base * (1. + mastery + bonus) * 0.3,
        );
        close(
            normal(&result, row, 2, 6850, "reaction.stellarSwirl"),
            base * (1. + mastery + 0.6) * 0.6,
        );
        // Odette's next Cryo hit receives only the 40% resistance reduction.
        close(
            normal(&result, row, 2, 7050, "direct.stellarSwirl"),
            2362.1649433305633 * cryo_res / 0.9,
        );
    }
}

#[test]
fn odette_and_vesna_add_the_same_bonus_to_their_own_direct_stellar_hits() {
    // The three-piece non-critical values come from the original evaluator.
    // These contacts have zero flat bonus. Add 20 percentage points to the
    // existing mastery and Cadenza bonuses before applying the other factors.
    for (role, tick, original, mastery, cadenza) in [
        (2, 7050, 2362.1649433305633, 100., 0.45),
        (0, 20250, 12580.027545022882, 125., 0.60),
    ] {
        let result = swap_fourth(role);
        let multiplier = 1. + 6. * mastery / (2000. + mastery) + cadenza;
        close(
            normal(&result, 0, role, tick, "direct.stellarSwirl"),
            original,
        );
        close(
            normal(&result, 1, role, tick, "direct.stellarSwirl"),
            original * (multiplier + 0.2) / multiplier,
        );
    }
}

#[test]
fn ordinary_hydro_swirl_preview_uses_sixty_percent_in_its_own_bonus_pool() {
    let mut input: Value = serde_json::from_str(SAMPLE).unwrap();
    let owner = &mut input["team"]["profiles"][3];
    owner["character"]["params"] = json!({"Faruzan":{"q_ratio":0}});
    for (count, bonus) in [(3, 0.), (4, 0.6)] {
        for item in &mut owner["artifacts"].as_array_mut().unwrap()[..count] {
            item["set_name"] = json!(SET);
        }
        let request = json!({"operation":"transformative","input":owner});
        let result = execute_json(&request.to_string()).unwrap();
        close(
            &result["swirl_hydro"],
            1446.8535 * 0.6 * (1. + 16. * 100. / 2100. + bonus) * 0.9,
        );
    }
}
