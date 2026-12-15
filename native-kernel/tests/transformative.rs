use mona_native::execute_json;
use serde_json::{json, Value};

fn input(role: &str, weapon: &str, co: u8, params: Value) -> Value {
    json!({
        "character":{"name":role,"level":90,"ascend":false,"skill1":9,"skill2":9,"skill3":9,
                     "constellation":co,"params":{(role):params}},
        "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "artifact_config":null,"enemy":null,"artifacts":[],"buffs":[]
    })
}

fn amber() -> Value {
    input("Amber", "HuntersBow", 0, json!({"c6_active":false}))
}

fn preview(input: &Value) -> Value {
    execute_json(&json!({"operation":"transformative","input":input}).to_string()).unwrap()
}

fn near(value: &Value, expected: f64) {
    let actual = value.as_f64().unwrap();
    assert!(
        (actual - expected).abs() < 1e-9 * expected.abs().max(1.),
        "{actual} expected {expected}"
    );
}

const BASE: f64 = 1446.8535;

#[test]
fn old_and_extension_roles_share_all_thirteen_fields_at_their_real_resistances() {
    for mut x in [
        amber(),
        input(
            "Anastasya",
            "HuntersBow",
            0,
            json!({
                "protection":0,"radiance":0,"honors":0,"burst_active":false
            }),
        ),
    ] {
        x["enemy"] = json!({"level":130,"pyro_res":-0.4,"electro_res":0.3,"physical_res":0.8,
            "cryo_res":0.1,"dendro_res":0.,"hydro_res":0.5});
        let r = preview(&x);
        assert_eq!(r.as_object().unwrap().len(), 13);
        for (field, ratio, resistance) in [
            ("swirl_cryo", 0.6, 0.9),
            ("swirl_hydro", 0.6, 0.5),
            ("swirl_electro", 0.6, 0.7),
            ("swirl_pyro", 0.6, 1.2),
            ("overload", 2.75, 1.2),
            ("electro_charged", 2., 0.7),
            ("shatter", 3., 1. / 4.2),
            ("superconduct", 1.5, 0.9),
            ("bloom", 2., 1.),
            ("hyperbloom", 3., 1.),
            ("burgeon", 3., 1.),
            ("burning", 0.25, 1.2),
        ] {
            near(&r[field], BASE * ratio * resistance);
        }
        near(&r["crystallize"], 1851.060302734375);
    }
}

#[test]
fn crystallize_reads_the_shard_table_and_mastery_only() {
    let mut x = amber();
    x["buffs"] = json!([
        {"name":"ElementalMastery","config":{"ElementalMastery":{"value":500}}},
        {"name":"ShieldStrength","config":{"ShieldStrength":{"p":40}}},
        {"name":"IndependentDamageMultiplier","config":{"IndependentDamageMultiplier":{"p":175}}}
    ]);
    for (level, base) in [
        (1, 91.1791000366211),
        (50, 786.7919311523438),
        (90, 1851.060302734375),
        (95, 1986.),
        (100, 2121.),
    ] {
        x["character"]["level"] = json!(level);
        near(
            &preview(&x)["crystallize"],
            base * (1. + 40. * 500. / (9. * 1900.)),
        );
    }
}

#[test]
fn lauma_seed_prayer_and_crit_exclude_burning_and_follow_actual_burst_level() {
    let mut x = input(
        "Lauma",
        "ApprenticesNotes",
        2,
        json!({
            "talent1_active":true,"talent2_mode":1,"skill_res_minus_active":true,
            "pale_hymn_active":true,"grass_count":1
        }),
    );
    let em = 315.;
    let bonus = 1. + 16. * em / (2000. + em);
    for (burst, prayer) in [(9, 10.), (12, 10.902)] {
        x["character"]["skill3"] = json!(burst);
        let h = preview(&x);
        for (field, ratio) in [("bloom", 2.), ("hyperbloom", 3.), ("burgeon", 3.)] {
            near(
                &h[field],
                (BASE * ratio * bonus + em * prayer) * 1.075 * 1.15,
            );
        }
        near(&h["burning"], BASE * 0.25 * bonus * 0.9);
    }
    x["character"]["params"]["Lauma"]["talent2_mode"] = json!(2);
    x["character"]["params"]["Lauma"]["pale_hymn_active"] = json!(false);
    near(&preview(&x)["bloom"], BASE * 2. * bonus * 1.075);
}

#[test]
fn ordinary_swirl_bonuses_do_not_leak_into_unrelated_reactions() {
    let ifa = input(
        "Ifa",
        "ApprenticesNotes",
        0,
        json!({
            "p3_active":false,"c4_active":false,"rescue_essentials":10
        }),
    );
    let r = preview(&ifa);
    let term = 1. + 16. * 96. / 2096.;
    near(&r["swirl_pyro"], BASE * 0.6 * (term + 0.15) * 0.9);
    near(&r["electro_charged"], BASE * 2. * (term + 0.15) * 0.9);
    near(&r["superconduct"], BASE * 1.5 * term * 0.9);
    let mut mizuki = input(
        "YumemizukiMizuki",
        "ApprenticesNotes",
        6,
        json!({
            "talent2_rate":0,"enhanced_state":true,"c1_reaction_active":true
        }),
    );
    let h = preview(&mizuki);
    let em = 115. * 1.1;
    let damage = BASE * 0.6 * (1. + 16. * em / (2000. + em) + em * 0.0045);
    near(&h["swirl_electro"], (damage + 11. * em) * 1.3 * 1.05);
    near(
        &h["bloom"],
        BASE * 2. * (1. + 16. * em / (2000. + em)) * 0.9,
    );
    mizuki["character"]["params"]["YumemizukiMizuki"]["c1_reaction_active"] = json!(false);
    near(&preview(&mizuki)["swirl_pyro"], damage * 1.3 * 1.05);
    mizuki["character"]["params"]["YumemizukiMizuki"]["c1_reaction_active"] = json!(true);
    mizuki["character"]["constellation"] = json!(0);
    near(&preview(&mizuki)["swirl_hydro"], damage * 0.9);
}

#[test]
fn the_shared_polestar_replaces_mityas_field_and_does_not_stack_shred() {
    let mut x = input(
        "Mitya",
        "ApprenticesNotes",
        2,
        json!({
            "core_mode":1,"beacons":0,"crit_stacks":0,"on_field":true,"polestar":false,"field_hits":0
        }),
    );
    let amount = BASE * (1. + 16. * 223. / 2223.);
    for (own, manual) in [(false, false), (true, false), (false, true), (true, true)] {
        x["character"]["params"]["Mitya"]["polestar"] = json!(own);
        x["buffs"] = if manual {
            json!([{"name":"ResonancePolestarField",
            "config":{"ResonancePolestarField":{"stacks":2}}}])
        } else {
            json!([])
        };
        let damage = preview(&x);
        let active = own || manual;
        near(
            &damage["shatter"],
            amount * 3. * if active { 1.15 } else { 0.9 },
        );
        near(
            &damage["superconduct"],
            amount * 1.5 * if active { 1.05 } else { 0.9 },
        );
    }
    let source = "buff field = ResonancePolestarField({stacks: 2})
        state shared = { buffs: [field] }
        state own = { buffs: [], character: {field_hits: 12} }
        dmg a = Mitya.OverflowStellar @shared
        dmg b = Mitya.OverflowStellar @own
        result = a.direct_stellarconduct.e / b.direct_stellarconduct.e";
    let dsl =
        execute_json(&json!({"operation":"dsl","input":x,"source":source}).to_string()).unwrap();
    near(&dsl["result"], 1.5 / 2.);
    // Shared field persists with C1 or an idle core, but neither grants C2 shred.
    for (co, mode, em) in [(1, 1, 100.), (2, 0, 100.)] {
        x["character"]["constellation"] = json!(co);
        x["character"]["params"]["Mitya"]["core_mode"] = json!(mode);
        let h = preview(&x);
        let amount = BASE * (1. + 16. * em / (2000. + em));
        near(&h["shatter"], amount * 3. * 1.15);
        near(&h["superconduct"], amount * 1.5 * 0.9);
    }
}

#[test]
fn nahidas_mark_combines_with_laumas_seed_critical_rate_once() {
    let mut x = input(
        "Lauma",
        "ApprenticesNotes",
        0,
        json!({
            "talent1_active":true,"talent2_mode":1,"skill_res_minus_active":false,
            "pale_hymn_active":false,"grass_count":1
        }),
    );
    for marked in [false, true] {
        x["buffs"] =
            json!([{"name":"NahidaC2","config":{"NahidaC2":{"def_minus":true,"marked":marked}}}]);
        let r = preview(&x);
        let amount = BASE * (1. + 16. * 315. / 2315.);
        for (key, ratio) in [("bloom", 2.), ("hyperbloom", 3.), ("burgeon", 3.)] {
            near(
                &r[key],
                amount * ratio * 0.9 * if marked { 1.35 } else { 1.15 },
            );
        }
        near(
            &r["burning"],
            amount * 0.25 * 0.9 * if marked { 1.2 } else { 1. },
        );
        near(&r["overload"], amount * 2.75 * 0.9);
    }
}

#[test]
fn dsl_and_search_recompute_the_selected_field_from_the_current_artifacts() {
    let x = amber();
    let bag: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/single.json"
    ))
    .unwrap();
    let value = |em: f64| BASE * 2.75 * (1. + 16. * em / (2000. + em)) * 0.9;
    for source in [
        "dmg t = Amber.transformative\nresult = t.overload",
        "state bare = { buffs: [] }\ndmg t = Amber.transformative @bare\nresult = t.overload",
    ] {
        let run = |body: Value| execute_json(&body.to_string()).unwrap();
        let dsl = run(json!({"operation":"dsl","input":x,"source":source}));
        near(&dsl["result"], value(0.));
        let gain = run(json!({"operation":"gain","input":x,"source":source,
            "stat":"ElementalMastery","step":23.,"count":1}));
        near(&gain["points"][0]["value"], value(23.));
        let best = run(json!({"operation":"search","input":x,"source":source,
            "inventory":bag["inventory"],"limit":2,"verify":true}));
        assert_eq!(best["rows"][0]["ids"][2], 6);
        near(&best["rows"][0]["value"], value(187.));
        near(&best["rows"][1]["value"], value(0.));
    }
}

#[test]
fn removed_independent_star_and_lunar_reactions_are_not_dsl_fields() {
    for field in [
        "moonfall",
        "moonelectro",
        "mooncrystallize",
        "stellarconduct",
        "stellarswirl_anemo",
        "stellarswirl_cryo",
    ] {
        let source = format!("dmg t = Amber.transformative\nresult = t.{field}");
        let error =
            execute_json(&json!({"operation":"dsl","input":amber(),"source":source}).to_string())
                .unwrap_err();
        assert!(error.to_string().contains(field), "{error}");
    }
}
