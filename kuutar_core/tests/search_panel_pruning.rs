use kuutar_core::execute_json;
use serde_json::{json, Value};

const SETS: [&str; 4] = [
    "GladiatorsFinale",
    "EmblemOfSeveredFate",
    "NoblesseOblige",
    "BlizzardStrayer",
];

fn item_id(slot: usize, choice: usize) -> usize {
    1 + slot + 5 * ((5 * choice + 3 * slot) % 8)
}

fn rolls(slot: usize, choice: usize, tied: bool) -> [f64; 3] {
    if tied {
        return [0.; 3];
    }
    let big = (1u64 << 47) as f64;
    [
        [big, -big, 0.5, -0.75, 0.125][slot],
        ((choice % 4) as f64 - 2.) / 1024.,
        ((choice % 6) as f64 - 3.) / 16.,
    ]
}

// This fixture has no mastery outside the three direct rolls per piece.
// Enumerate all 8^5 combinations without invoking either search algorithm.
fn check(tied: bool, ascending: bool) {
    let data: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/search.json"
    ))
    .unwrap();
    let mut input = data["input"].clone();
    input.as_object_mut().unwrap().remove("constraint");
    input["artifacts"] = json!([]);
    let mut inventory = Vec::new();
    for slot in 0..5 {
        for choice in 0..8 {
            let mut item = data["inventory"][slot * 4].clone();
            item["id"] = json!(item_id(slot, choice));
            item["set_name"] = json!(SETS[choice % 4]);
            let mut stats: Vec<_> = rolls(slot, choice, tied)
                .map(|x| json!(["ElementalMastery", x]))
                .into();
            stats.insert(choice % 3, json!(["CriticalRate", 0.0625]));
            item["sub_stats"] = json!(stats);
            inventory.push(item);
        }
    }
    let mut expected = Vec::new();
    for mut index in 0..32768 {
        let mut value = 0.;
        let mut ids = [0; 5];
        for (slot, id) in ids.iter_mut().enumerate() {
            let choice = index % 8;
            index /= 8;
            *id = item_id(slot, choice);
            for x in rolls(slot, choice, tied) {
                value += x;
            }
        }
        expected.push((value, ids));
    }
    expected.sort_by(|(a, ids), (b, other)| {
        let order = a.partial_cmp(b).unwrap();
        (if ascending { order } else { order.reverse() }).then(ids.cmp(other))
    });
    expected.truncate(37);
    for workers in [1, 6] {
        inventory.reverse();
        let q = json!({"operation":"search", "input":input, "algorithm":"bounded",
            "threads":workers,"inventory":inventory,"limit":37,"verify":false,
            "goal":{"kind":"panel","metric":"elemental_mastery",
                "direction":if ascending {"asc"}else{"desc"}}});
        let report = execute_json(&q.to_string()).unwrap();
        assert_eq!(report["covered"], 32768);
        assert!(report["pruned_by_rank"].as_u64().unwrap() > 0);
        assert_eq!(report["matched_is_exact"], false);
        let rows = report["rows"].as_array().unwrap();
        assert_eq!(rows.len(), expected.len());
        for (row, (value, ids)) in rows.iter().zip(&expected) {
            assert_eq!(row["value"], *value);
            assert_eq!(row["ids"], json!(ids));
        }
    }
}

#[test]
fn equal_panel_scores_keep_the_smallest_slot_ids_across_sets() {
    check(true, false);
}

#[test]
fn mixed_and_repeated_roll_positions_keep_their_float_order() {
    check(false, true);
    check(false, false);
}

#[test]
fn extreme_rolls_report_only_real_candidate_overflow() {
    let data: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/search.json"
    ))
    .unwrap();
    let mut input = data["input"].clone();
    input.as_object_mut().unwrap().remove("constraint");
    input["artifacts"] = json!([]);
    let mut inventory = Vec::new();
    for i in [0, 1, 4, 8, 12, 16] {
        let mut piece = data["inventory"][i].clone();
        piece["sub_stats"] = json!([]);
        piece["set_name"] = json!(SETS[3]);
        inventory.push(piece);
    }
    let mut q = json!({"operation":"search", "input":input,"inventory":inventory,
        "goal":{"kind":"panel","metric":"elemental_mastery","direction":"desc"},
        "limit":1,"verify":false});
    for x in [1e308, -1e308] {
        // Neither real flower can overflow, but mixing their largest
        // individual rolls would create a synthetic pair of equal signs.
        q["inventory"][0]["sub_stats"] = json!([["CriticalRate", 0.0625], ["ElementalMastery", x]]);
        q["inventory"][1]["sub_stats"] = json!([["ElementalMastery", -x], ["ElementalMastery", x]]);
        q["algorithm"] = json!("exhaustive");
        let exact = execute_json(&q.to_string()).unwrap();
        q["algorithm"] = json!("bounded");
        assert_eq!(execute_json(&q.to_string()).unwrap()["rows"], exact["rows"]);
        q["inventory"][1]["sub_stats"][0][1] = json!(x);
        let error = execute_json(&q.to_string()).unwrap_err();
        assert_eq!(error.stage, "panel");
        assert!(error.field.starts_with("candidate[2, 5, 9, 13, 17].stats["));
        assert_eq!(error.reason, "non-finite attribute");
    }
}
