use kuutar_core::execute_json;
use serde_json::{json, Value};

fn request() -> Value {
    let mut inventory = Vec::new();
    for (slot, (name, main, value)) in [
        ("Flower", "HPFixed", 4780.),
        ("Feather", "ATKFixed", 311.),
        ("Sand", "DEFPercentage", 0.583),
        ("Goblet", "PyroBonus", 0.466),
        ("Head", "CriticalRate", 0.311),
    ]
    .into_iter()
    .enumerate()
    {
        for (j, (atk, cd, em, er)) in [
            (0.0816, 0.1088, 32.64, 0.0906),
            (0.0874, 0.1166, 34.97, 0.0971),
            (0.0932, 0.1244, 37.30, 0.1036),
            (0.1050, 0.1398, 41.96, 0.1166),
            (0.1166, 0.1554, 46.62, 0.1296),
        ]
        .into_iter()
        .enumerate()
        {
            inventory.push(json!({
                "id":5*slot+j+1,"slot":name,"set_name":"EmblemOfSeveredFate",
                "star":5,"level":20,"main_stat":[main,value],
                "sub_stats":[["ATKPercentage",atk],["CriticalDamage",cd],
                             ["ElementalMastery",em],["Recharge",er]]
            }));
        }
    }
    json!({
        "operation":"search","threads":1,"algorithm":"bounded","limit":100,"verify":false,
        "input":{
            "character":{"name":"Amber","level":90,"ascend":false,"constellation":0,
                         "skill1":9,"skill2":9,"skill3":9,"params":{"Amber":{"c6_active":false}}},
            "weapon":{"name":"HuntersBow","level":90,"ascend":false,"refine":1,"params":"NoConfig"},
            "artifacts":[],"buffs":[],"artifact_config":null,"enemy":null
        },
        "inventory":inventory
    })
}

fn xiangling(overload_rate: f64) -> Value {
    let mut q = request();
    q["input"]["character"]["name"] = json!("Xiangling");
    q["input"]["character"]["params"] = json!("NoConfig");
    q["input"]["weapon"]["name"] = json!("BeginnersProtector");
    q["goal"] = json!({"name":"XianglingDefault","params":{"XianglingDefault":{
        "recharge_demand":1.8,"melt_rate":0,"vaporize_rate":0,"overload_rate":overload_rate
    }}});
    q
}

fn check(q: &Value) -> Value {
    let mut reference = q.clone();
    reference["algorithm"] = json!("exhaustive");
    let full = execute_json(&reference.to_string()).unwrap();
    let ranked = execute_json(&q.to_string()).unwrap();
    assert_eq!(ranked["rows"], full["rows"]);
    assert_eq!(ranked["covered"], 3125);
    assert_eq!(ranked["rechecked"], 100);
    let skipped = ranked["pruned_by_rank"].as_u64().unwrap();
    assert!(skipped > 0, "no rank pruning for {}", q["goal"]);
    assert_eq!(ranked["evaluated"].as_u64().unwrap() + skipped, 3125);
    assert_eq!(ranked["matched_is_exact"], false);
    ranked["rows"][0].clone()
}

#[test]
fn common_element_damage_prunes_without_changing_the_best_build() {
    let mut q = request();
    q["goal"] = json!({"name":"PyroDamage","params":{"PyroDamage":{"skill":1,"method":0,"t":0}}});
    let best = check(&q);
    assert_eq!(best["ids"], json!([5, 10, 15, 20, 25]));
    // 408 base ATK, five 11.66% rolls, 300% scaling and the Pyro goblet.
    let atk = 408. * (1. + 0.24 + 5. * 0.1166) + 311.;
    let expected = atk * 3. * 1.466 * 0.45 * (1. + 0.361 * 1.277);
    assert!((best["value"].as_f64().unwrap() - expected).abs() < 1e-9);
}

#[test]
fn reaction_search_uses_each_candidates_own_mastery() {
    let best = check(&xiangling(0.7));
    assert_eq!(best["ids"], json!([5, 10, 15, 20, 25]));
    // 329.1 mastery includes Xiangling's ascension. The Emblem bonus uses
    // the actual 184.8% recharge even though the objective caps it at 180%.
    let burst = 960.03 * 2.016 * (1. + 0.466 + 0.25 * 1.848) * 0.45 * (1. + 0.361 * 1.277);
    let overload = 1446.8535 * 2.75 * (1. + 16. * 329.1 / 2329.1) * 0.9;
    let expected = 1.8 * (burst + 0.7 * overload);
    assert!((best["value"].as_f64().unwrap() - expected).abs() < 1e-9);
}

#[test]
fn common_targets_keep_top_hundred_across_scaling_stats_and_reaction_directions() {
    let mut q = request();
    for name in ["MaxATK", "MaxDEF", "MaxHP", "MaxEM", "MaxRecharge"] {
        q["goal"] = json!({"name":name,"params":"NoConfig"});
        check(&q);
    }
    for (i, name) in [
        "PyroDamage",
        "CryoDamage",
        "HydroDamage",
        "ElectroDamage",
        "AnemoDamage",
        "DendroDamage",
        "GeoDamage",
        "PhysicalDamage",
        "MaxMelt",
        "ExpectMelt",
        "MaxVaporize",
        "ExpectVaporize",
    ]
    .into_iter()
    .enumerate()
    {
        for t in 0..2 {
            q["goal"] = json!({"name":name,"params":{(name):{"t":t,"method":i%3,"skill":i%5}}});
            check(&q);
        }
    }
}

#[test]
fn reaction_bounds_include_swirl_flat_damage_and_seed_crits() {
    let mut q = request();
    q["input"]["enemy"] = json!({"level":130,"pyro_res":-0.4,"electro_res":0.3,
        "physical_res":0.8,"cryo_res":0.1,"dendro_res":0.,"hydro_res":0.5});
    q["input"]["buffs"] = json!([
        {"name":"NahidaC2","config":{"NahidaC2":{"def_minus":false,"marked":true}}},
        {"name":"LaumaTalent2","config":{"LaumaTalent2":{"mode":1}}},
        {"name":"YumemizukiMizukiC1","config":{"YumemizukiMizukiC1":{"em":100}}}
    ]);
    // Exhaustive reference scores from the pre-bound kernel. Venti has 1100
    // flat swirl damage. Seed crit rate is 35%, burning crit rate is 20%.
    for (role, weapon, options, params, expected) in [
        (
            "Venti",
            "HuntersBow",
            json!({"song_of_time_rate":0,"c6_crit_dmg":false}),
            json!({"swirl_rate":0.7}),
            6375.529004665168,
        ),
        (
            "Fischl",
            "HuntersBow",
            json!({"magus":false,"overload_rate":0,
            "electro_charged_rate":0,"coordinated_attack_rate":0}),
            json!({"aggravate_rate":0,"hyperbloom_rate":0.95}),
            15672.399118954638,
        ),
        (
            "Nahida",
            "ApprenticesNotes",
            json!({"c4_e_count":4}),
            json!({"em_requirement":600,"spread_rate":0,"bloom_count":1.5,
            "burn_duration":2.2,"pryo_teammate_count":0}),
            13162166.257821744,
        ),
    ] {
        let name = format!("{role}Default");
        q["input"]["character"]["name"] = json!(role);
        q["input"]["character"]["params"] = json!({(role): options});
        q["input"]["weapon"]["name"] = json!(weapon);
        q["goal"] = json!({"name":name,"params":{(name): params}});
        assert_eq!(check(&q)["value"].as_f64(), Some(expected));
    }
}

#[test]
fn undefined_mastery_ratios_report_the_real_build_even_for_unused_reactions() {
    for (term, mastery, stage) in [
        ("overload", -2096, "transformative"),
        ("crystallize", -1400, "transformative"),
        ("common.expectation", -1400, "hit"),
    ] {
        let mut q = if term == "overload" {
            // Xiangling has 96 innate mastery. The overload multiplier is
            // zero, but this expression is still evaluated by the DSL.
            xiangling(0.)
        } else {
            request()
        };
        if term == "common.expectation" {
            q["goal"] =
                json!({"name":"ExpectMelt","params":{"ExpectMelt":{"skill":0,"method":0,"t":0}}});
        } else if term == "crystallize" {
            q["source"] = json!("dmg t=Amber.transformative hidden=t.crystallize result=0");
        }
        for p in q["inventory"].as_array_mut().unwrap() {
            p["sub_stats"][2][1] = json!(if p["id"] == 25 { mastery } else { 0 });
        }
        for algorithm in ["exhaustive", "bounded"] {
            q["algorithm"] = json!(algorithm);
            let e = execute_json(&q.to_string()).unwrap_err();
            assert_eq!(e.stage, stage);
            assert_eq!(e.field, format!("candidate[1, 6, 11, 16, 25].{term}"));
            assert_eq!(e.reason, "non-finite result");
        }
    }
}
