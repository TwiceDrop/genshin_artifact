use kuutar_core::execute_json;
use serde_json::{json, Value};

fn run(request: &Value) -> Value {
    execute_json(&request.to_string()).unwrap()
}

fn moon_party(with_lauma: bool) -> Value {
    let mut buffs = vec![
        json!({"name":"SpinMoonSerenade","config":{"SpinMoonSerenade":{"effect_active":true}}}),
    ];
    if with_lauma {
        buffs.push(json!({"name":"LaumaTalent1","config":{"LaumaTalent1":{"em":800}}}));
    }
    let origins: Vec<_> = buffs.iter().map(|b| json!({"name":b["name"]})).collect();
    let support = run(
        &json!({"operation":"support","character":"Nefer","buffs":origins,
        "sources":[],"artifact_effect_mode":"auto","artifact_config":{}}),
    );
    let config = &support["effectiveArtifactConfig"];
    assert_eq!(
        config["config_spin_moon_serenade"]["moon_state"],
        if with_lauma { 2 } else { 1 }
    );
    // Stand in for 544 from artifact rolls and 120 from the weapon.
    buffs.push(json!({"name":"ElementalMastery","config":{"ElementalMastery":{"value":664}}}));
    let gear: Vec<_> = ["Flower", "Feather", "Sand", "Goblet", "Head"]
        .iter()
        .enumerate()
        .map(|(i, slot)| {
            let main = match i {
                0 => json!(["HPFixed", 4780]),
                1 => json!(["ATKFixed", 311]),
                _ => json!(["ATKPercentage", 0.466]),
            };
            json!({"id":i+1,"set_name":if i<4 {"RealmMirrorNight"} else {"Scholar"},
            "slot":slot,"level":20,"star":5,"main_stat":main,"sub_stats":[]})
        })
        .collect();
    json!({"character":{"name":"Nefer","level":81,"ascend":false,"constellation":0,"skill1":0,"skill2":9,"skill3":8,
        "params":{"Nefer":{"veil_stacks":4,"full_moon":true,"c4_shadow_dance_active":false}}},
        "weapon":{"name":"ApprenticesNotes","level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "buffs":buffs,"artifacts":gear,"artifact_config":config})
}

fn moon_hit(input: &Value) -> Value {
    run(
        &json!({"operation":"hit","input":input,"skill":{"index":11,"config":"NoConfig"},"branch":"direct_moonbloom"}),
    )
}

#[test]
fn moonlight_automatic_mastery_reaches_hit_search_and_gain_once() {
    let mut input = moon_party(true);
    let h = moon_hit(&input);
    assert_eq!(h["panel"]["elemental_mastery"], 1064.);
    assert!(h["panel"]["sources"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["source"] == "SpinMoonSerenade"
            && row["stat"] == "ElementalMastery"
            && row["amount"] == 120.));
    assert_eq!(h["detail"]["modifiers"]["reaction_bonus"], 0.2);
    assert_eq!(
        moon_hit(&moon_party(false))["panel"]["elemental_mastery"],
        1004.
    );
    let mut explicit = input.clone();
    explicit["buffs"][0]["lock"] = json!(true);
    let off = moon_hit(&explicit);
    assert_eq!(off["panel"]["elemental_mastery"], 944.);
    assert_eq!(off["detail"]["modifiers"]["reaction_bonus"], 0.1);
    assert!(
        h["direct_moonbloom"]["expectation"].as_f64().unwrap()
            > off["direct_moonbloom"]["expectation"].as_f64().unwrap()
    );
    explicit["buffs"][0]["lock"] = json!(false);
    explicit["buffs"][0]["config"]["SpinMoonSerenade"]["mode"] = json!(2);
    assert_eq!(
        h["direct_moonbloom"],
        moon_hit(&explicit)["direct_moonbloom"]
    );
    let extra = input["buffs"][0].clone();
    input["buffs"].as_array_mut().unwrap().push(extra);
    let goal = json!({"kind":"panel","metric":"elemental_mastery","direction":"desc"});
    let gain = run(
        &json!({"operation":"gain","input":input,"goal":goal,"stat":"ElementalMastery","step":23,"count":1}),
    );
    assert_eq!(gain["base"], 1064.);
    assert_eq!(gain["points"][0]["value"], 1087.);
    let inventory = input["artifacts"].take();
    input["artifacts"] = json!([]);
    for algorithm in ["bounded", "exhaustive"] {
        let search = run(
            &json!({"operation":"search","input":input,"inventory":inventory,
            "algorithm":algorithm,"limit":1,"goal":goal,"verify":true}),
        );
        assert_eq!(search["rows"][0]["value"], 1064.);
    }
}

#[test]
fn moonlight_manual_choice_applies_to_both_sets_and_preserves_legacy_zero() {
    for (mode, em, crit, bonus) in [(0, 0., 0., 0.), (1, 60., 0.15, 0.2), (2, 120., 0.3, 0.2)] {
        let mut input = moon_party(mode != 2);
        input["buffs"][0] =
            json!({"name":"RealmMirrorNight","config":{"RealmMirrorNight":{"mode":mode}}});
        for piece in &mut input["artifacts"].as_array_mut().unwrap()[..4] {
            piece["set_name"] = json!("SpinMoonSerenade");
        }
        let reverse = moon_hit(&input);
        assert_eq!(reverse["panel"]["elemental_mastery"], 864. + em);
        assert_eq!(reverse["panel"]["critical"], 0.05);
        assert_eq!(reverse["detail"]["modifiers"]["reaction_bonus"], bonus);

        let mut input = moon_party(mode != 2);
        input["buffs"][0]["config"]["SpinMoonSerenade"]["mode"] = json!(mode);
        input["artifact_config"]["config_realm_mirror_night"]["moon_reaction_bonus"] = json!(2);
        let hit = moon_hit(&input);
        assert_eq!(hit["panel"]["elemental_mastery"], 944. + em);
        assert_eq!(hit["panel"]["critical"], 0.05 + crit);
        assert_eq!(hit["detail"]["modifiers"]["reaction_bonus"], bonus);
    }
    let mut input = moon_party(true);
    input["buffs"][0]["config"]["SpinMoonSerenade"] = json!({"mode":0,"rate":0.1});
    let old = moon_hit(&input);
    assert_eq!(old["panel"]["elemental_mastery"], 944.);
    assert_eq!(old["panel"]["critical"], 0.35);
    assert_eq!(old["detail"]["modifiers"]["reaction_bonus"], 0.2);
    input["buffs"][0]["config"]["SpinMoonSerenade"] = json!({"effect_active":true});
    input["buffs"].as_array_mut().unwrap().push(json!({
        "name":"RealmMirrorNight","config":{"RealmMirrorNight":{"mode":1}}
    }));
    let shared = moon_hit(&input);
    assert_eq!(shared["panel"]["elemental_mastery"], 1004.);
    assert_eq!(shared["panel"]["critical"], 0.2);
    assert_eq!(shared["detail"]["modifiers"]["reaction_bonus"], 0.2);
    input["buffs"][3]["lock"] = json!(true);
    assert_eq!(moon_hit(&input)["panel"]["elemental_mastery"], 1064.);
    input["buffs"][3]["lock"] = json!(false);
    input["buffs"][3]["config"]["RealmMirrorNight"]["effect_active"] = json!(false);
    assert_eq!(moon_hit(&input)["panel"]["critical"], 0.35);
    input["buffs"][0] = json!({"name":"RealmMirrorNight","config":{"RealmMirrorNight":{"mode":3}}});
    let error = execute_json(&json!({"operation":"panel","input":input}).to_string()).unwrap_err();
    assert!(error.field.ends_with(".mode"));
}

fn qiqi() -> Value {
    json!({
        "source_id":"preset:healer",
        "triggers":{"qiqiTalisman":true,"qiqiC6":true},
        "input":{
            "character":{"name":"Qiqi","level":90,"ascend":false,"constellation":6,
                "skill1":9,"skill2":9,"skill3":9,"params":{"Qiqi":{"stellar_conduct_state":false}}},
            "weapon":{"name":"DullBlade","level":90,"ascend":false,"refine":1,"params":"NoConfig"},
            "artifacts":[{"id":4,"slot":"Feather","level":20,"star":5,"set_name":"GladiatorsFinale",
                "main_stat":["ATKFixed",311],"sub_stats":[]}],
            "buffs":[{"name":"ATKFixed","config":{"ATKFixed":{"value":100}}}]
        }
    })
}

#[test]
fn only_front_line_recipients_get_qiqis_sixth_constellation_from_current_equipment() {
    let mut request = json!({
        "operation":"support","character":"Fischl","buffs":[],"sources":[qiqi()],
        "artifact_effect_mode":"custom","artifact_config":{"config_thundersoother":{"rate":0.3}}
    });
    let result = run(&request);
    assert_eq!(
        result["effectiveArtifactConfig"],
        request["artifact_config"]
    );
    assert_eq!(
        result["sources"][0]["automatic"],
        json!([
            {"name":"QiqiTalent2StellarConduct","config":"NoConfig","source_character":"Qiqi",
             "source_id":"preset:healer","source_effect":"preset:healer:QiqiTalent2StellarConduct"},
            // 287 base ATK + 185 weapon + 311 feather + 100 manual flat ATK.
            {"name":"QiqiC6StellarConduct","config":{"QiqiC6StellarConduct":{"atk":883.0}},
             "source_character":"Qiqi","source_id":"preset:healer","source_effect":"preset:healer:QiqiC6StellarConduct"}
        ])
    );
    request["sources"][0]["triggers"]["recipientOnField"] = json!(false);
    assert_eq!(
        run(&request)["sources"][0]["effectNames"],
        json!(["QiqiTalent2StellarConduct"])
    );
}

#[test]
fn set_inference_prefers_linked_sources_then_declared_and_catalog_owners() {
    let mut source = qiqi();
    source["triggers"] = json!({});
    let request = json!({
        "operation":"support","character":"Fischl","sources":[source],
        "buffs":[
            {"name":"ATKFixed","source_id":"preset:healer","source_character":"Furina"},
            {"name":"CustomBonus","source_character":"Mitya"},
            {"name":"ExtensionEffect","source_buff":"JahodaTalent2"},
            {"name":"JahodaTalent2"},
            {"name":"VodyanitsaSignature"}
        ],
        "artifact_config":{"config_blizzard_strayer":{"critical_bonus":0.2}},
        "artifact_effect_mode":"auto"
    });
    let result = run(&request);
    let config = &result["effectiveArtifactConfig"];
    assert_eq!(
        config["config_gilded_dreams"],
        json!({"same_count":1,"diff_count":2,"rate":1})
    );
    assert_eq!(config["config_marechaussee_hunter"]["stack"], 0);
    assert_eq!(config["config_disenchantment_in_deep_shadow"]["rate"], 1);
    assert_eq!(config["config_realm_mirror_night"]["moon_state"], 1);
    assert_eq!(config["config_heavens_gift"]["on_field_element"], 1);
    assert_eq!(config["config_blizzard_strayer"]["critical_bonus"], 0.2);
}

#[test]
fn manual_effect_precedence_does_not_hide_other_weapon_sources() {
    let mut donor = qiqi();
    donor["input"]["weapon"] = json!({
        "name":"AthameArtis","level":90,"ascend":false,"refine":1,
        "params":{"AthameArtis":{"rate":0.5,"magus":true}}
    });
    let mut request = json!({
        "operation":"support","character":"Fischl","sources":[donor],"artifact_effect_mode":"auto",
        "buffs":[{"name":"ATKPercentage"},{"name":"QiqiTalent2StellarConduct"},
                 {"name":"QiqiC6StellarConduct","source_id":"other"}]
    });
    let first = run(&request);
    let report = &first["sources"][0];
    assert_eq!(
        report["effectNames"],
        json!([
            "ATKPercentage",
            "QiqiTalent2StellarConduct",
            "QiqiC6StellarConduct"
        ])
    );
    assert_eq!(
        report["automatic"][0]["source_effect"],
        "preset:healer:AthameArtis:team-attack"
    );
    // R1's 16% is multiplied by the 1.75 secret rite factor at half coverage.
    let p = report["automatic"][0]["config"]["ATKPercentage"]["p"]
        .as_f64()
        .unwrap();
    assert!((p - 14.).abs() < 1e-12);
    assert_eq!(report["automatic"][1]["name"], "QiqiC6StellarConduct");
    request["buffs"][0]["source_effect"] = report["automatic"][0]["source_effect"].clone();
    request["buffs"][2]["source_id"] = json!("preset:healer");
    let second = run(&request);
    assert_eq!(second["sources"][0]["automatic"], json!([]));
    assert_eq!(second["sources"][0]["effectNames"], report["effectNames"]);
}

#[test]
fn only_successful_panels_reserve_gear_and_contribute_to_the_party() {
    let mut first = qiqi();
    first["source_id"] = json!("preset:dancer");
    first["input"]["character"]["name"] = json!("Odette");
    first["input"]["character"]["constellation"] = json!(0);
    first["input"]["character"]["params"] = json!({"Odette":{
        "radiance_mode":1,"marvelous_splendor_stacks":1,"snow_swan_dream":false,"solo_dance_double":false
    }});
    first["triggers"] = json!({"odetteStacks":5,"odetteSplendor":true});
    let mut request = json!({
        "operation":"support","character":"Fischl","buffs":[],"sources":[first, qiqi()],"artifact_effect_mode":"auto"
    });
    let result = run(&request);
    assert_eq!(
        result["sources"][0]["error"],
        "奥黛塔受益华彩层数超出当前命座上限"
    );
    assert_eq!(
        result["sources"][1]["automatic"][1]["name"],
        "QiqiC6StellarConduct"
    );
    request["sources"][0]["input"]["character"]["constellation"] = json!(1);
    let result = run(&request);
    assert_eq!(
        result["sources"][0]["automatic"][0]["name"],
        "OdetteMarvelousSplendor"
    );
    assert_eq!(result["sources"][1]["occupied"], true);
    request["sources"][0]["input"]["weapon"]["level"] = json!(0);
    let result = run(&request);
    assert!(result["sources"][0]["error"]
        .as_str()
        .unwrap()
        .contains("sources[0].input.weapon.level"));
    assert_eq!(
        result["sources"][1]["automatic"][1]["name"],
        "QiqiC6StellarConduct"
    );
}

#[test]
fn qiqi_radiance_exports_the_corrected_c2_panel_to_c6() {
    let mut source = qiqi();
    source["input"]["artifacts"] = json!([]);
    source["input"]["buffs"] = json!([]);
    let mut r = json!({"operation":"support","character":"Kaeya","sources":[source],
        "buffs":[],"artifact_effect_mode":"auto"});
    let attack = |r: &Value| {
        run(r)["sources"][0]["automatic"][1]["config"]["QiqiC6StellarConduct"]["atk"]
            .as_f64()
            .unwrap()
    };
    assert_eq!(attack(&r), 472.);
    r["sources"][0]["input"]["character"]["params"]["Qiqi"]["stellar_conduct_state"] = json!(true);
    // C2 is 50% of the 287 + 185 base attack, not the published 0.5 flat.
    assert_eq!(attack(&r), 708.);
}

#[test]
fn full_vodyanitsa_payload_reaches_panel_but_unrelated_fields_still_fail() {
    let mut input = qiqi()["input"].clone();
    let common =
        json!({"hp":50000,"constellation":6,"e_level":10,"on_field":true,"ordinary_mode":true});
    let mut buffs = Vec::new();
    for name in [
        "VodyanitsaE",
        "VodyanitsaA1",
        "VodyanitsaA4",
        "VodyanitsaC1",
        "VodyanitsaC2",
        "VodyanitsaC6",
        "VodyanitsaSignature",
    ] {
        let mut p = common.clone();
        if name == "VodyanitsaSignature" {
            p["refine"] = json!(1);
            p["boosted"] = json!(false);
            p["stacks"] = json!(2);
        }
        buffs.push(json!({"name":name,"source":"preset:hydro","config":{(name):p}}));
    }
    input["buffs"] = json!(buffs);
    let mut r = json!({"operation":"panel","input":input});
    // 472 base, +8% signature, +311 feather, +400 from C1.
    assert!((run(&r)["atk"].as_f64().unwrap() - 1220.76).abs() < 1e-8);
    r["input"]["buffs"][0]["config"]["VodyanitsaE"]["unknown"] = json!(42);
    assert!(execute_json(&r.to_string())
        .unwrap_err()
        .field
        .contains("unknown"));
    r["input"]["buffs"][0]["config"]["VodyanitsaE"] = common;
    r["input"]["buffs"][0]["config"]["VodyanitsaE"]["hp"] = json!("invalid");
    assert!(execute_json(&r.to_string())
        .unwrap_err()
        .field
        .contains("hp"));
}

#[test]
fn linked_vodyanitsa_c2_keeps_ordinary_crit_out_of_cryo_and_anemo_stellar_swirl() {
    let mut donor = qiqi();
    donor["source_id"] = json!("preset:hydro");
    donor["triggers"] = json!({});
    let mut recipient = donor["input"].clone();
    recipient["character"]["constellation"] = json!(0);
    recipient["artifacts"] = json!([]);
    recipient["buffs"] = json!([]);
    donor["input"] = recipient.clone();
    let water = &mut donor["input"];
    water["character"]["name"] = json!("Vodyanitsa");
    water["character"]["constellation"] = json!(2);
    water["character"]["params"] = json!({"Vodyanitsa":{
        "e_active":false,"song_active":false,"ordinary_mode":false,"c1_active":false,
        "c2_active":true,"c4_stacks":0,"on_field":true
    }});
    water["weapon"]["name"] = json!("ApprenticesNotes");

    let sandrone = json!({"Sandrone":{"stellar_base_active":true,
        "em_conversion_active":true,"c1_team_stellar":true,"c6_elevate_active":true}});
    for (name, weapon, index, params, branch, expected) in [
        (
            "Kaeya",
            "DullBlade",
            11,
            json!("NoConfig"),
            "normal",
            [1., 0.5],
        ),
        (
            "Vesna",
            "DullBlade",
            17,
            json!({"Vesna":{"stance":true,"radiance":true,
            "disciplinary_stacks":0,"anemo_cryo_count":1,"other_count":1}}),
            "direct_stellarswirl",
            [0.5, 1.1],
        ),
        (
            "Sandrone",
            "WasterGreatsword",
            5,
            sandrone.clone(),
            "direct_stellarconduct",
            [0.5, 1.1],
        ),
        (
            "Sandrone",
            "WasterGreatsword",
            18,
            sandrone,
            "direct_stellarswirl",
            [0.5, 1.1],
        ),
    ] {
        recipient["character"]["name"] = json!(name);
        recipient["character"]["params"] = params;
        recipient["weapon"]["name"] = json!(weapon);
        for (mode, expected_cd) in ["ordinary", "stellar"].into_iter().zip(expected) {
            let result = run(
                &json!({"operation":"support","character":name,"stellar_mode":mode,
                "buffs":[],"sources":[donor],"artifact_effect_mode":"auto"}),
            );
            let effect = &result["sources"][0]["automatic"][0];
            assert_eq!(effect["name"], "VodyanitsaC2");
            recipient["buffs"] = json!([{"name":effect["name"],"config":effect["config"],
                "source":effect["source_id"]}]);
            let hit = run(&json!({"operation":"hit","input":recipient,"branch":branch,
                "skill":{"index":index,"config":"NoConfig"}}));
            let cd = hit[branch]["critical"].as_f64().unwrap()
                / hit[branch]["non_critical"].as_f64().unwrap()
                - 1.;
            assert!(
                (cd - expected_cd).abs() < 1e-12,
                "{name} {branch} {mode} CD = {cd}"
            );
        }
    }
}
