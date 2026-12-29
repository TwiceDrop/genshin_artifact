use kuutar_core::{execute_json, execute_json_with_control, SearchControl};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};

fn checked(body: &Value) -> Value {
    execute_json(&body.to_string()).unwrap()
}

fn close(v: &Value, expected: f64) {
    assert!(
        (v.as_f64().unwrap() - expected).abs() < 1e-11,
        "{v} != {expected}"
    );
}

fn config() -> Value {
    let mut settings = json!({});
    for name in [
        "atk",
        "atk_p",
        "hp",
        "hp_p",
        "def",
        "def_p",
        "recharge",
        "elemental_mastery",
        "critical",
        "critical_damage",
    ] {
        let active = matches!(name, "critical" | "critical_damage" | "atk_p");
        settings[format!("{name}_use")] = json!(active);
        settings[format!("{name}_weight")] = json!(if active { 1. } else { 0. });
    }
    json!({"name":"ArtifactEff","config":{"ArtifactEff":settings}})
}

fn flower(id: u64, star: u8, level: u8, subs: Value) -> Value {
    json!({"id":id,"slot":"Flower","set_name":"EpochalAdvent","star":star,"level":level,
        "main_stat":["HPFixed",4780],"sub_stats":subs})
}

#[test]
fn potential_counts_only_substats_and_preserves_input_order_on_ties() {
    let four = json!([
        ["CriticalRate", 0.039],
        ["HPPercentage", 0.058],
        ["ATKPercentage", 0.058],
        ["Recharge", 0.065]
    ]);
    let request = json!({"operation":"potential","pf":config(),"inventory":[
        flower(33,5,20,four.clone()),flower(18,5,17,four.clone()),flower(9,5,20,four),
    ]});
    let rows = checked(&request);
    assert_eq!(rows[0][0], 18);
    close(&rows[0][1], 2. + 0.199 / 0.058 / 16. + 0.132 / 0.039 / 16.);
    assert_eq!(rows[1], json!([33, 2.]));
    assert_eq!(rows[2], json!([9, 2.]));
    let mut manual = request;
    manual["pf"]["config"]["ArtifactEff"]["hp_use"] = json!(true);
    manual["pf"]["config"]["ArtifactEff"]["hp_weight"] = json!(1.);
    manual["pf"]["config"]["ArtifactEff"]["critical_weight"] = json!(0.2);
    let changed = checked(&manual);
    close(&changed[1][1], 1.2);
    manual["pf"]["config"] = json!("NoConfig");
    assert_eq!(checked(&manual), json!([[33, 0.], [18, 0.], [9, 0.]]));
}

#[test]
fn three_substats_add_a_new_weighted_stat_before_the_next_equal_roll() {
    let three = json!([
        ["CriticalRate", 0.039],
        ["HPPercentage", 0.058],
        ["Recharge", 0.065]
    ]);
    let rows = checked(&json!({"operation":"potential","pf":config(),"inventory":[
        flower(1,5,16,three.clone()),flower(2,5,12,three),
    ]}));
    // HP main, existing HP%, CR and ER remove 150+100+75+100 from 1100.
    let fourth = (100. * (0.199 / 4. / 0.058) + 75. * (0.264 / 4. / 0.078)) / 675.;
    assert_eq!(rows[0][0], 2);
    close(
        &rows[0][1],
        1. + fourth + (0.132 / 4. / 0.039 + fourth) / 4.,
    );
    close(&rows[1][1], 1. + fourth);
}

#[test]
fn four_and_three_star_caps_and_maximum_roll_denominators_are_distinct() {
    let four = json!([
        ["CriticalRate", 0.031],
        ["HPPercentage", 0.05],
        ["ATKFixed", 16],
        ["Recharge", 0.052]
    ]);
    let rows = checked(&json!({"operation":"potential","pf":config(),"inventory":[
        flower(1,4,16,four.clone()),flower(2,4,13,four.clone()),flower(3,3,12,four),
    ]}));
    close(&rows[0][1], 1. + 0.106 / 0.031 / 16.);
    assert_eq!(rows[1], json!([1, 1.]));
    assert_eq!(rows[2], json!([3, 1.]));
    let invalid =
        json!({"operation":"potential","pf":config(),"inventory":[flower(4,4,17,json!([]))]});
    assert_eq!(
        execute_json(&invalid.to_string()).unwrap_err().field,
        "inventory[0].level"
    );
}

fn input(role: &str, weapon: &str, params: Value) -> Value {
    json!({"character":{"name":role,"level":90,"ascend":false,"constellation":0,
        "skill1":9,"skill2":9,"skill3":9,"params":params},
        "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "artifacts":[],"buffs":[]})
}

#[test]
fn static_score_includes_main_and_limits_combined_melt_and_vaporize_coverage() {
    let mut goblet = flower(
        2,
        5,
        20,
        json!([["CriticalRate", 0.039], ["ElementalMastery", 23.]]),
    );
    goblet["slot"] = json!("Goblet");
    goblet["main_stat"] = json!(["PyroBonus", 0.466]);
    let mut request = json!({"operation":"artifact_rank",
        "input":input("Gaming","WasterGreatsword",json!({"Gaming":{"hp_above50":true,"c2_rate":0}})),
        "goal":{"name":"GamingDefault","params":{"GamingDefault":{"melt_rate":0.125,"vaporize_rate":0.375}}},
        "inventory":[flower(1,5,20,json!([["ATKFixed",19.],["ATKPercentage",0.058]])),goblet]});
    for (melt, coverage) in [(0.125, 0.5), (1., 1.)] {
        request["goal"]["params"]["GamingDefault"]["melt_rate"] = json!(melt);
        let rows = checked(&request);
        assert_eq!(rows[0][0], 2);
        close(
            &rows[0][1],
            (2. * 0.466 / 0.058 + 1. + coverage) / (5.1 + coverage),
        );
        close(&rows[1][1], 1.1 / (5.1 + coverage));
    }
    request["goal"] = json!({"name":"MaxATK","params":"NoConfig"});
    assert_eq!(
        execute_json(&request.to_string()).unwrap_err().field,
        "artifact_rank.goal"
    );
}

fn kaeya() -> Value {
    json!({"operation":"theoretical_set","input":input("Kaeya","DullBlade",json!("NoConfig")),
        "goal":{"name":"MaxATK","params":"NoConfig"},"seed":321})
}

#[test]
fn theoretical_uses_the_actual_goal_and_reports_empty_for_a_constant_dsl() {
    let mut request = kaeya();
    request["goal"]["use_dsl"] = json!(true);
    request["goal"]["dsl_source"] = json!("result = 1");
    let result = checked(&request);
    assert_eq!(result["complete"], true);
    assert_eq!(result["candidates"], 0);
    assert_eq!(result["results"], json!([]));
    request["goal"] = json!({"kind":"panel","metric":"atk","direction":"asc"});
    assert_eq!(checked(&request)["results"], json!([]));
    request["goal"]["bounds"] = json!({"hp":{"min":15000.}});
    assert_eq!(
        execute_json(&request.to_string()).unwrap_err().field,
        "theoretical_set.goal"
    );
    request["goal"] = json!({"name":"YumemizukiMizukiStellarSwirl"});
    assert_eq!(
        execute_json(&request.to_string()).unwrap_err().field,
        "theoretical_set.goal"
    );
}

#[test]
fn theoretical_atk_samples_all_limited_sets_and_only_three_atk_mains() {
    let result = checked(&kaeya());
    assert_eq!(result["complete"], true);
    assert_eq!(result["seed"], 321);
    assert_eq!(result["candidates"], 66);
    let rows = result["results"].as_array().unwrap();
    assert_eq!(rows.len(), 11 + 11 * 10 / 2);
    assert!(rows
        .windows(2)
        .all(|pair| pair[0]["value"].as_f64() <= pair[1]["value"].as_f64()));
    let mut seen = std::collections::HashSet::new();
    let mut totals = [0.; 2];
    for (i, row) in rows.iter().enumerate() {
        assert!(seen.insert(row["set_type"].clone()));
        assert_eq!(
            row["stats"],
            json!(["ATKPercentage", "ATKPercentage", "ATKPercentage"])
        );
        assert_eq!(row["set_type"]["Set4"].is_string(), i < 11);
        totals[usize::from(i >= 11)] += row["value"].as_f64().unwrap();
    }
    // Exact inclusion probabilities from enumerating all four distinct
    // initial substats. ATK% can appear on flower and feather, flat ATK
    // on flower and three ATK% mains. E[rolls given inclusion] = 25/12.
    let flat = 67. / 4. * 25. / 12. * (0.5776422961421256 + 3. * 0.5597652158461555);
    let atk = 0.199 / 4. * 25. / 12. * 2. * 0.432139022427624;
    let mean = 408. * (1. + 0.466 * 3. + 0.18 + atk) + 311. + flat;
    assert!((totals[0] / 11. - mean).abs() < 1.);
    assert!((totals[1] / 55. - mean - 0.18 * 408.).abs() < 1.);
}

#[test]
fn theoretical_stop_retains_only_fully_sampled_combinations() {
    let stop = AtomicBool::new(false);
    let control = SearchControl {
        cancelled: &stop,
        progress: &|p| {
            if p.evaluated == 1 {
                stop.store(true, Ordering::Release);
            }
        },
    };
    let stopped = execute_json_with_control(&kaeya().to_string(), &control).unwrap();
    assert_eq!(stopped["evaluated"], 1);
    assert_eq!(stopped["complete"], false);
    assert_eq!(stopped["cancelled"], true);
    let rows = stopped["results"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    let repeated = execute_json_with_control(&kaeya().to_string(), &control).unwrap();
    assert_eq!(repeated["results"], json!([]));
    stop.store(false, Ordering::Release);
    let repeated = execute_json_with_control(&kaeya().to_string(), &control).unwrap();
    assert_eq!(repeated, stopped);
}

fn marks_profile(weights: Value, element: &str) -> Value {
    json!({"weights":weights,"base":{"atk":480,"hp":10000,"def":600},
        "element":element,"all_elements":false})
}

fn marks_item(pos: u8, main: &str, value: f64, subs: Value) -> Value {
    json!({"pos":pos,"main":[main,value],"subs":subs})
}

#[test]
fn marks_apply_weapon_refinement_and_emblem_before_normalizing_the_flower() {
    let mut profile = marks_profile(json!({"atk":75,"hp":20,"recharge":5}), "electro");
    profile["rule"] = json!({"name":"刻晴","cons":0,"weapon":"磐岩结绿","refinement":3,
        "energy_weapon":false,"sets":["绝缘"],"mains":[[0,"hpPlus"]],"attrs":{}});
    let flower = marks_item(
        0,
        "hpPlus",
        4780.,
        json!([["hp", 5.8275], ["recharge", 6.475]]),
    );
    let result = checked(&json!({"operation":"artifact_marks","query":{
        "kind":"build","profile":profile,"items":[flower]}}));
    // R3 Jade Cutter takes HP from 20 to 42.5, rounded to 43.
    // Emblem caps ER at ATK's 75. Flat ATK contributes 75/1.5 * 5 * 100/1000 = 25,
    // above flat HP's 22.0375. The four substats give a limit of 6*75 + 75 + 43 + 25 = 593.
    assert_eq!(result["title"], "刻晴-绿剑|绝缘4");
    assert_eq!(result["artifacts"][0]["subs"], json!([4.8, 8.3]));
    close(&result["total"], 13.1);
}

#[test]
fn marks_danica_combines_constellation_and_crit_threshold() {
    let mut profile = marks_profile(json!({"atk":100,"recharge":100}), "electro");
    let flower = marks_item(
        0,
        "hpPlus",
        4780.,
        json!([["atk",5.8275],["recharge",6.475],["cpct",3.885],["mastery",23.31]]),
    );
    // One roll per stat. Unrounded scores are 66 times the weighted rolls
    // divided by the flower limits 733 1/3, 683 1/3, 875 and 850 respectively.
    for (cons, cdmg, label, total) in [
        (0, 139.9, "通用", 18.0),
        (1, 139.9, "高配", 14.5),
        (0, 140., "战斗", 26.4),
        (1, 140., "高配|战斗", 23.3),
    ] {
        profile["rule"] = json!({"name":"达妮卡","cons":cons,"weapon":"","refinement":1,
            "energy_weapon":false,"sets":[],"mains":[[0,"hpPlus"]],"attrs":{"cpct":50,"cdmg":cdmg}});
        let result = checked(&json!({"operation":"artifact_marks","query":{
            "kind":"build","profile":profile,"items":[flower]}}));
        assert_eq!(result["title"], format!("达妮卡-{label}"));
        close(&result["total"], total);
    }
}

#[test]
fn marks_use_roll_units_and_complete_five_distinct_positions_for_a_grade() {
    // With CR alone, one of six rolls reaches 11, while an eight-roll
    // CR circlet has its main stat at the full two-roll limit.
    let mut request = json!({"operation":"artifact_marks","query":{"kind":"build",
        "profile":marks_profile(json!({"cpct":100}),"cryo"),
        "items":[marks_item(0,"hpPlus",4780.,json!([["cpct",3.885]])),
            marks_item(1,"atkPlus",311.,json!([["cpct",3.885]])),
            marks_item(2,"recharge",51.8,json!([["cpct",3.885]])),
            marks_item(3,"pyro",46.6,json!([["cpct",3.885]])),
            marks_item(4,"cpct",31.08,json!([]))]}});
    let build = checked(&request);
    assert_eq!(build["complete"], true);
    assert_eq!(build["grade"], "A");
    close(&build["total"], 110.);
    close(&build["average"], 22.);
    close(&build["artifacts"][0]["main"], 0.);
    close(&build["artifacts"][0]["subs"][0], 11.);
    close(&build["artifacts"][4]["main"], 66.);
    assert_eq!(build["artifacts"][0]["grade"], "C");
    assert_eq!(build["artifacts"][4]["grade"], "MAX");
    request["query"]["items"][4] = request["query"]["items"][0].clone();
    let duplicate = checked(&request);
    assert_eq!(duplicate["complete"], false);
    assert!(duplicate["grade"].is_null());
}

#[test]
fn marks_flat_atk_uses_the_fixed_weapon_and_raw_grade_precedes_rounding() {
    let item = marks_item(
        0,
        "hpPlus",
        4780.,
        json!([["atkPlus", 19.425], ["cpct", 6.96 * 3.885 / 11.]]),
    );
    let flat = marks_profile(json!({"atk":100}), "geo");
    let crit = marks_profile(json!({"cpct":100}), "geo");
    let build = checked(
        &json!({"operation":"artifact_marks","query":{"kind":"build","profile":crit,"items":[item]}}),
    );
    close(&build["artifacts"][0]["score"], 7.);
    assert_eq!(build["artifacts"][0]["grade"], "D");
    let rows = checked(
        &json!({"operation":"artifact_marks","query":{"kind":"inventory",
        "entries":[[item,flat],[item,crit]]}}),
    );
    assert_eq!(rows[0]["index"], 1);
    close(&rows[0]["score"], 7.);
    assert_eq!(rows[0]["grade"], "D");
    let ranking = checked(
        &json!({"operation":"artifact_marks","query":{"kind":"ranking","item":item,
        "groups":[[["Crit",crit]]]}}),
    );
    close(&ranking["characters"][0]["score"], 7.);
    assert_eq!(ranking["characters"][0]["grade"], "D");
    // 480 + 520 base, one flat ATK roll counts as 1/3 of an ATK% roll.
    // 66 * (1/3) / (6+1/3) = 3.47368... .
    close(&rows[1]["score"], 3.5);
}

#[test]
fn marks_choose_best_traveler_before_averaging_the_top_half() {
    let item = marks_item(3, "cryo", 46.62, json!([]));
    let a = marks_profile(json!({"dmg":100}), "pyro");
    let b = marks_profile(json!({"dmg":100}), "cryo");
    let r = checked(
        &json!({"operation":"artifact_marks","query":{"kind":"ranking","item":item,
        "groups":[[["Pyro",a]],[["Traveler P",a],["Traveler C",b]],[["Hydro",a]]]}}),
    );
    assert_eq!(r["characters"][0]["name"], "Traveler C");
    assert_eq!(r["characters"][1]["name"], "Pyro");
    close(&r["characters"][0]["score"], 66.);
    close(&r["score"], 33.);
    assert_eq!(r["grade"], "S");
}
