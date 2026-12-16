use kuutar_core::{execute_json, Failure};
use serde_json::{json, Value};

fn eval(name: &str, params: Value, source: &str) -> Result<Value, Failure> {
    execute_json(&json!({"operation":"dsl","input":{
        "character":{"name":name,"level":90,"ascend":false,"constellation":0,
            "skill1":9,"skill2":9,"skill3":9,"params":params},
        "weapon":{"name":if name=="Vesna"{"DullBlade"}else{"ApprenticesNotes"},"level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "artifacts":[],"buffs":[]},"source":source}).to_string())
}
fn mona(source: &str) -> Result<Value, Failure> {
    eval("Mona", json!("NoConfig"), source)
}

#[test]
fn typed_output_accepts_weights_and_aliases_without_losing_components() {
    let r = mona(
        r#"
       /* declare before using the branch */
       dmg opening = Mona.Q1
       spell = opening
       hit = spell.n
       other = spell["vaporize"]
       weight = max(1,2,3,4)
       prop current = Mona.atk
       best = select(current > 300 && current < 500, other, hit)
       result = min(10^9, best["e"] * weight, 1e7)
       print("hi",type(spell),type(hit),type(current),current>=400, -2^2, 2^3^2,hit, result)
    "#,
    )
    .unwrap();
    let a = &r["output"];
    assert_eq!(
        &a.as_array().unwrap()[..7],
        &[
            json!("\"hi\""),
            json!("normal_damage"),
            json!("damage_number"),
            json!("number"),
            json!(true),
            json!(-4.),
            json!(512.)
        ]
    );
    let normal = 472. * 7.9632 * 1.264 * 0.45 * 1.025;
    assert!((a[7]["expectation"].as_f64().unwrap() - normal).abs() < 1e-8);
    assert!((r["result"].as_f64().unwrap() - normal * 2. * 4.).abs() < 1e-8);
}

#[test]
fn declaration_order_accepts_forward_state_and_buff_references() {
    let r = mona(
        r#"
        prop b = Mona.atk @later
        state later = {buffs:[bonus,off],character:{},weapon:{}}
        buff bonus = ATKFixed({value:110})
        buff off = ATKFixed({value:"unused",active:false})
        prop a = Mona.atk
        result = b-a
    "#,
    )
    .unwrap();
    assert_eq!(r["result"], 110.);
}

#[test]
fn lightning_and_wind_direct_normal_alias_depends_on_state() {
    let r=eval("Vesna",json!({"Vesna":{"stance":true,"radiance":true,"anemo_cryo_count":1,"other_count":1,"disciplinary_stacks":0}}),
    "state dim={buffs:[],character:{radiance:false}}\ndmg on=Vesna.Burst\ndmg off=Vesna.Burst @dim\nprint(on.n.e,on.direct_stellarswirl.e, off.normal.e)").unwrap();
    assert_eq!(r["output"][0], r["output"][1]);
    assert_ne!(r["output"][0], r["output"][2]);
    let r=eval("Mitya",json!({"Mitya":{"core_mode":2,"beacons":2,"crit_stacks":4,"on_field":true,"polestar":true,"field_hits":0}}),
    "dmg h=Mitya.GradientStellar\nprint(h.normal.e,h.direct_stellarconduct.e)").unwrap();
    assert_eq!(r["output"][0], r["output"][1]);
}

#[test]
fn old_superconduct_name_and_constant_skill_parameters_are_reusable() {
    let r = mona("dmg t=Mona.transformative\nresult=t.super_conduct-t.superconduct").unwrap();
    assert_eq!(r["result"], 0.);
    let r =
        mona("a=1\ndmg h=Mona.Q1({c6_omen:true, c6_charged_stack:a + 1})\nresult=h.n.e").unwrap();
    assert!(r["result"].as_f64().unwrap() > 0.);
}

#[test]
fn malformed_expressions_and_states_report_the_actual_source_position() {
    for (s, text) in [
        ("// test\nresult=select(2, 3, 4)", "bool"),
        ("// test\nresult=1+true", "number"),
        ("// test\nstate x={buffs:[missing]} result=1", "missing"),
        (
            "// test\nstate x={buffs:[], weapon:{missing:true}} result=1",
            "missing",
        ),
        ("// test\nprop b=Mona.atk @unknown result=b", "unknown"),
        ("// test\ndmg h=Mona.Q1 result=h.n.missing", "missing"),
    ] {
        let e = mona(s).unwrap_err();
        assert!(
            e.field.contains("source[2:") && e.to_string().contains(text),
            "{e}"
        );
    }
}
