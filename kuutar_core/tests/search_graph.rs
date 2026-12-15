use kuutar_core::execute_json;
use serde_json::{json, Value};

fn request() -> Value {
    let mut sample: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/search.json"
    ))
    .unwrap();
    // This set adds its own normal attack ratio on top of each skill's.
    for piece in sample["inventory"].as_array_mut().unwrap() {
        piece["set_name"] = json!("EchoesOfAnOffering");
    }
    json!({"operation":"search","input":{
        "character":{"name":"Skirk","level":90,"ascend":false,"constellation":0,
          "skill1":9,"skill2":9,"skill3":9,"params":{"Skirk":{"death_crossing_stacks":0,
          "team_has_hydro_cryo":false,"c2_atk_bonus":false}}},
        "weapon":{"name":"DullBlade","level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "artifacts":[],"buffs":[],"artifact_config":{},"enemy":null},
        "inventory":sample["inventory"],"limit":1024,"algorithm":"bounded","verify":false})
}

#[test]
fn scalar_hits_and_combo_scores_preserve_every_build_and_component() {
    let mut q = request();
    // Best scores from the independent pre-optimization evaluation (76da109).
    let cases = [
        ("dmg a=Skirk.Skill1 result=a.n.e", 3965.8031904417076),
        ("buff b=ATKFixed({value:121}) state s={buffs:[b]} dmg a=Skirk.Skill1 @s result=a.n.c", 7186.126126634904),
        ("dmg a=Skirk.Skill1 dmg b=Skirk.Skill2 dmg c=Skirk.Skill3 result=a.n.e+2*b.n.c+c.n.n", 18310.49383026508),
        ("buff p=ATKFixed({value:121}) state s={buffs:[p]} dmg a=Skirk.Skill1 dmg b=Skirk.Skill2 @s result=a.n.e+b.n.e", 7860.574453363277),
        ("dmg a=Skirk.Skill1 dmg b=Skirk.Skill2({void_rift_count:3}) result=a.n.e+b.n.e", 8313.455334134855),
        ("dmg a=Skirk.Skill1 dmg b=Skirk.Skill2 result=a.n.e+b.m.e", 10827.687121974133),
        ("dmg a=Skirk.Skill1 dmg b=Skirk.SkillCharged result=a.n.e+b.n.e", 7482.318429930784),
    ];
    for (source, expected) in cases {
        q["source"] = json!(source);
        q["verify"] = json!(false);
        let ranked = execute_json(&q.to_string()).unwrap();
        q["verify"] = json!(true);
        let checked = execute_json(&q.to_string()).unwrap();
        assert_eq!(ranked["rechecked"], 1024);
        assert_eq!(checked["verified"], 1024);
        assert_eq!(ranked["rows"], checked["rows"], "{source}");
        let best = ranked["rows"][0]["value"].as_f64().unwrap();
        assert!((best - expected).abs() < 1e-9, "{source}: {best}");
    }
}

#[test]
fn unused_invalid_expression_is_still_checked_for_a_one_hit_result() {
    let mut q = request();
    q["source"] = json!("dmg h=Skirk.Skill1\nunused=1/0\nresult=h.n.e");
    let error = execute_json(&q.to_string()).unwrap_err();
    assert_eq!(error.stage, "graph");
    assert!(error.field.ends_with("source[2:9]"));
    assert_eq!(error.reason, "non-finite result");
}

#[test]
fn overflow_in_a_later_hit_keeps_its_skill_and_component() {
    let mut q = request();
    // One candidate. Its first hit is finite but the second expectation overflows,
    // even though the expression only asks for non-critical damage.
    q["inventory"]
        .as_array_mut()
        .unwrap()
        .retain(|p| p["id"].as_u64().unwrap() % 4 == 0);
    q["inventory"][0]["sub_stats"][0] = json!(["ATKFixed", 5.4e307]);
    q["source"] = json!("dmg a=Skirk.Skill1 dmg b=Skirk.Skill3 result=a.n.n-b.n.n");
    for verify in [false, true] {
        q["verify"] = json!(verify);
        let error = execute_json(&q.to_string()).unwrap_err();
        assert_eq!(error.stage, "hit");
        assert_eq!(
            error.field,
            "candidate[4, 8, 12, 16, 20].Skill3.expectation"
        );
        assert_eq!(error.reason, "non-finite result");
    }
}
