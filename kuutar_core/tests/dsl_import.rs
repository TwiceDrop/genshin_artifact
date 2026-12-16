use kuutar_core::{execute_json, Failure};
use serde_json::{json, Value};

fn validate(source: &str) -> Result<Value, Failure> {
    execute_json(&json!({"operation":"validate_dsl","source":source}).to_string())
}

fn bind(source: &str) -> Result<Value, Failure> {
    execute_json(&json!({"operation":"dsl","source":source,"input":{
        "character":{"name":"Mona","level":90,"ascend":false,"constellation":0,
            "skill1":9,"skill2":9,"skill3":9,"params":"NoConfig"},
        "weapon":{"name":"ApprenticesNotes","level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "artifacts":[],"buffs":[]}}).to_string())
}

#[test]
fn syntax_does_not_guess_a_recipient_or_bind_an_objective() {
    for source in [
        "dmg h = Future.Unknown({fumo:\"future\"})\nresult = h.unknown.e",
        "dmg h = Mona.Unknown\nresult = h.normal.e",
        "prop a = Mona.missing\nresult = a",
        "result = missing_function(1)",
        "dmg h = Mona.Q1({fumo:\"future\"})\nresult = h.n.e",
        "prop a = Mona.atk",
        "state x = {buffs:[],weapon:{missing:true}}\nresult=1",
    ] {
        assert_eq!(validate(source).unwrap(), true, "{source}");
        assert_eq!(bind(source).unwrap_err().stage, "dsl", "{source}");
    }
}

#[test]
fn forward_segment_references_use_the_same_parser_as_execution() {
    let source = "// 合成\r\nprop b = Mona.atk @later\nstate later = {buffs:[boost]}\nbuff boost = ATKFixed({value:110})\nprop a = Mona.atk\nresult = b-a";
    assert_eq!(validate(source).unwrap(), true);
    assert_eq!(bind(source).unwrap()["result"], 110.);
}

#[test]
fn syntax_errors_keep_line_and_column_and_reject_dangling_references() {
    for (source, field) in [
        ("result =", "source[1:9]"),
        ("// 中文\r\nresult =", "source[2:9]"),
        ("state a = {buffs:[]}\n// tail\nresult =", "source[3:9]"),
        ("dmg h = Mona.Q1 @missing", "source[1:18]"),
        ("buff b = NoSuchBuff({})", "source[1:10]"),
    ] {
        let error = validate(source).unwrap_err();
        assert_eq!(error.stage, "dsl", "{source}");
        assert_eq!(error.field, field, "{source}");
    }
    for source in [
        "state x = {buffs:[absent]}",
        "state x = {buffs:[]}\nstate x = {buffs:[]}",
        "state x = {buffs:[],buffs:[]}",
        "result = (2 + )",
        "result = 1/0",
        "result = true + 2",
    ] {
        assert_eq!(validate(source).unwrap_err().stage, "dsl", "{source}");
    }
}

#[test]
fn syntax_keeps_direct_damage_fields_and_blocks_removed_independent_reactions() {
    for key in [
        "moonfall",
        "moonelectro",
        "mooncrystallize",
        "stellarconduct",
        "stellarswirl_anemo",
        "stellarswirl_cryo",
    ] {
        for expr in [format!("h.{key}.e"), format!("alias[\"{key}\"].e")] {
            let source = format!("dmg h = Mona.Q1\nalias = (h)\nresult = {expr}");
            assert_eq!(validate(&source).unwrap_err().stage, "dsl", "{source}");
        }
    }
    assert!(validate("dmg h = Mona.Q1\nresult = h[name].e").is_err());
    assert_eq!(
        validate("dmg h = Mona.Q1\nresult = h.direct_mooncrystallize.e").unwrap(),
        true
    );
}
