use kuutar_core::execute_json;
use serde_json::{json, Value};

fn skirk(width: usize) -> Value {
    let song: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json"
    ))
    .unwrap();
    let sample: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/search.json"
    ))
    .unwrap();
    let mut input = song["team"]["profiles"][0].clone();
    input["character"]["params"] = json!({"Skirk":{"death_crossing_stacks":0,
        "team_has_hydro_cryo":false,"c2_atk_bonus":false}});
    input["artifacts"] = json!([]);
    let mut inventory = Vec::new();
    // Copies deliberately create exact ties, including at the Top 100 cutoff.
    for slot in 0..5 {
        for i in 0..width {
            let mut item = sample["inventory"][4 * slot + i % 4].clone();
            item["id"] = json!(1 + slot * width + i);
            inventory.push(item);
        }
    }
    inventory.reverse();
    json!({"operation":"search", "algorithm":"bounded", "input":input,
        "inventory":inventory, "limit":100, "verify":false, "auto_threads":true})
}

fn check_parallel(q: &Value, workers: usize) -> Value {
    let run = |request: &Value| execute_json(&request.to_string()).unwrap();
    let actual = run(q);
    let mut reference = q.clone();
    reference.as_object_mut().unwrap().remove("auto_threads");
    reference["algorithm"] = json!("exhaustive");
    reference["threads"] = json!(1);
    reference["verify"] = json!(true);
    let expected = run(&reference);
    assert_eq!(actual["threads_used"], workers);
    assert_eq!(actual["complete"], true);
    assert_eq!(actual["rechecked"], 100);
    assert_eq!(actual["covered"], expected["candidates"]);
    assert_eq!(actual["rows"], expected["rows"]);
    actual
}

#[test]
fn custom_formula_bounds_keep_the_exhaustive_top_hundred() {
    let mut q = skirk(8);
    let workers = std::thread::available_parallelism().unwrap().get().min(4);
    q["threads"] = json!(workers);
    for source in [
        "prop a = Skirk.atk result = a",
        "dmg h = Skirk.Skill1 prop a = Skirk.atk result = h.normal.e - a",
        "buff b = ATKFixed({value:121}) state s = {buffs:[b]} dmg h = Skirk.Skill1 @s result = h.n.e",
    ] {
        q["goal"] = json!({"use_dsl":true,"dsl_source":source});
        let actual = check_parallel(&q, workers);
        assert!(actual["pruned_by_rank"].as_u64().unwrap() > 0, "{source}");
    }
}

#[test]
fn compiled_objective_changes_parallelism_for_the_same_inventory() {
    let mut q = skirk(5);
    q["goal"] = json!({"kind":"panel","metric":"atk","direction":"desc"});
    check_parallel(&q, 1);
    q["goal"] = Value::Null;
    q["source"] = json!("dmg h = Skirk.Skill1\nresult = h.normal.e");
    check_parallel(&q, 1);
    // Four references share just one compiled hit.
    q["source"] = json!("dmg h = Skirk.Skill1\nresult = h.n.e + h.n.c + h.n.e + h.n.n");
    check_parallel(&q, 1);
    q["source"] = json!("dmg a = Skirk.Skill1\ndmg b = Skirk.Skill2\ndmg c = Skirk.Skill3\ndmg d = Skirk.Skill4\nresult = a.normal.e + b.normal.e + c.normal.e + d.normal.e");
    let cores = std::thread::available_parallelism().unwrap().get();
    check_parallel(&q, cores.min(4));
    q["source"] = json!("buff b = ATKFixed({value:121}) state s = {buffs:[b]} dmg h = Skirk.Skill1 @s result = h.n.e");
    check_parallel(&q, cores.min(4));
    let terms = (0..12)
        .map(|i| format!("(p+{i})*p"))
        .collect::<Vec<_>>()
        .join("+");
    q["source"] = json!(format!("prop p = Skirk.atk\nresult = {terms}"));
    check_parallel(&q, cores.min(4));
}

#[test]
fn auto_respects_filtered_size_device_cap_and_explicit_thread_requests() {
    let mut q = skirk(8);
    q["source"] = json!("dmg h = Skirk.Skill1\nresult = h.n.e");
    let cores = std::thread::available_parallelism().unwrap().get();
    let cap = if cfg!(any(target_os = "android", target_os = "ios")) {
        4
    } else {
        6
    };
    check_parallel(&q, cores.min(cap));
    // Only four pieces remain per slot, reducing 32,768 builds to 1,024.
    let excluded: Vec<_> = (1..=40).filter(|i| (i - 1) % 8 >= 4).collect();
    q["filter"] = json!({"excluded_ids":excluded});
    check_parallel(&q, 1);
    q["threads"] = json!(2);
    check_parallel(&q, 2);
    for key in ["threads", "filter", "auto_threads"] {
        q.as_object_mut().unwrap().remove(key);
    }
    check_parallel(&q, 1);
}

#[test]
fn panel_rank_pruning_preserves_ties_with_multiple_workers() {
    let mut q = skirk(7);
    q["goal"] = json!({"kind":"panel","metric":"atk","direction":"asc"});
    let cores = std::thread::available_parallelism().unwrap().get();
    check_parallel(&q, cores.min(4));
}

#[test]
fn excluded_unknown_set_is_harmless_but_an_equipped_one_keeps_its_error() {
    let mut q = skirk(4);
    q["source"] = json!("prop a = Skirk.atk\nresult = a");
    q["inventory"][0]["set_name"] = json!("UnknownSet");
    q["filter"] = json!({"excluded_ids":[20]});
    check_parallel(&q, 1);
    q["filter"] = Value::Null;
    let error = execute_json(&q.to_string()).unwrap_err();
    assert_eq!(error.stage, "input");
    assert!(error.field.ends_with("artifact[20].set_name"));
    assert_eq!(error.reason, "unsupported value UnknownSet");
}
