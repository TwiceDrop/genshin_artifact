//! Run explicitly with --release --test search_timing -- --ignored --nocapture.
//! This diagnostic has no speed assertions and never reads a user inventory.
use mona_native::execute_json;
use serde_json::{json, Value};

fn median(samples: &[Value], key: &str) -> u64 {
    let mut times: Vec<_> = samples.iter().map(|r| r[key].as_u64().unwrap()).collect();
    times.sort_unstable();
    times[times.len() / 2]
}

#[test]
#[ignore = "local single-character timing, warm calls share the process"]
fn batch_costs() {
    let sample: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/search.json"
    ))
    .unwrap();
    let mut input = sample["input"].clone();
    let constraint = input.as_object_mut().unwrap().remove("constraint").unwrap();
    input["artifacts"] = json!([]);
    let mut request = json!({"operation":"search","input":input,"constraint":constraint,
        "inventory":sample["inventory"],"limit":100,"verify":false});
    for (algorithm, threads) in [("exhaustive", 1), ("bounded", 1), ("bounded", 4)] {
        for target in ["ordinary", "bare", "repeated", "separate"] {
            request["algorithm"] = json!(algorithm);
            request["threads"] = json!(threads);
            request["source"] = sample["targets"][target].clone();
            let body = request.to_string();
            let first = execute_json(&body).unwrap();
            assert_eq!(first["covered"], 1024);
            assert_eq!(first["matched"], 1024);
            assert_eq!(first["rechecked"], 100);
            let warm: Vec<_> = (0..11)
                .map(|_| {
                    let r = execute_json(&body).unwrap();
                    assert_eq!(r["rows"], first["rows"]);
                    r
                })
                .collect();
            let fields = ["prepare_us", "evaluate_us", "return_us"];
            println!(
                "{} {} {} first={:?} median={:?}",
                algorithm,
                threads,
                target,
                fields.map(|k| first[k].as_u64().unwrap()),
                fields.map(|k| median(&warm, k))
            );
        }
    }
}

#[test]
#[ignore = "larger synthetic inventory for interval pruning"]
fn panel_pruning() {
    let sample: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/search.json"
    ))
    .unwrap();
    let mut input = sample["input"].clone();
    input.as_object_mut().unwrap().remove("constraint");
    input["artifacts"] = json!([]);
    let mut inventory = Vec::new();
    for copy in 0..3 {
        for item in sample["inventory"].as_array().unwrap() {
            let mut a = item.clone();
            a["id"] = json!(item["id"].as_u64().unwrap() + 20 * copy);
            inventory.push(a);
        }
    }
    let mut request = json!({"operation":"search","input":input,"inventory":inventory,
        "goal":{"kind":"panel","metric":"critical_damage","direction":"desc",
                  "bounds":{"critical_damage":{"min":1.6}}},
        "limit":100,"verify":false});
    let mut rows = Value::Null;
    for (algorithm, threads) in [("exhaustive", 1), ("bounded", 1), ("bounded", 4)] {
        request["algorithm"] = json!(algorithm);
        request["threads"] = json!(threads);
        let response = execute_json(&request.to_string()).unwrap();
        assert_eq!(response["covered"], 248832);
        assert_eq!(response["rechecked"], 100);
        if rows.is_null() {
            rows = response["rows"].clone()
        } else {
            assert_eq!(rows, response["rows"]);
        }
        println!(
            "panel {algorithm} {threads} evaluated={} stats={} rank={} evaluate_us={}",
            response["evaluated"],
            response["pruned_by_stats"],
            response["pruned_by_rank"],
            response["evaluate_us"]
        );
    }
}
