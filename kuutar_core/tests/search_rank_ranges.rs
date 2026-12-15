use kuutar_core::execute_json;
use serde_json::{json, Value};

fn search(character: &str, params: Value, weapon: &str, goal: Value) -> Value {
    let mut inventory = vec![];
    for (i, (slot, stat, main)) in [
        ("Flower", "HPFixed", 4780.),
        ("Feather", "ATKFixed", 311.),
        ("Sand", "ATKPercentage", 0.466),
        ("Goblet", "CryoBonus", 0.466),
        ("Head", "CriticalRate", 0.311),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..6 {
            let x = (5 - j) as f64;
            let atk = if i == 2 {
                json!(["ATKFixed", 12. * x])
            } else {
                json!(["ATKPercentage", 0.041 * x])
            };
            inventory.push(json!({
                "id":100*i+j+1, "slot":slot, "star":5, "level":20,
                "set_name":"GladiatorsFinale", "main_stat":[stat,main],
                "sub_stats":[atk,["ElementalMastery",19.*x],["CriticalDamage",0.06*x],["Recharge",0.05*x]]
            }));
        }
    }
    json!({"operation":"search","input":{
        "character":{"name":character,"level":90,"ascend":false,"constellation":0,
            "skill1":9,"skill2":9,"skill3":9,"params":params},
        "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "artifacts":[],"buffs":[],"artifact_config":{},"enemy":null},
        "goal":goal,"inventory":inventory,"limit":100,"verify":false,"threads":1,
        "algorithm":"bounded"})
}

fn compare(mut q: Value) -> Value {
    let fast = execute_json(&q.to_string()).unwrap();
    q["algorithm"] = json!("exhaustive");
    q["inventory"].as_array_mut().unwrap().reverse();
    let exact = execute_json(&q.to_string()).unwrap();
    assert_eq!(exact["evaluated"], 7776);
    assert_eq!(fast["covered"], 7776);
    assert_eq!(fast["rechecked"], 100);
    assert_eq!(fast["rows"], exact["rows"]);
    assert!(
        fast["pruned_by_rank"].as_u64().unwrap() > 0,
        "expected rank pruning, best {}",
        exact["rows"][0]
    );
    fast
}

#[test]
fn nicole_grant_and_recharge_cap_keep_the_exhaustive_top_hundred() {
    let q = search(
        "Nicole",
        json!({"Nicole":{"divine_blessing_active":true,"ascended_blessing_active":true,
        "magus_arcane_active":true,"c2_extra_atk_active":true,"c2_res_minus_active":true,
        "c4_atk_buff_ratio":1,"c6_def_ignore_active":true}}),
        "ApprenticesNotes",
        json!({"name":"NicoleDefault","params":{"NicoleDefault":{"recharge_demand":140,"field_atk":2800,
        "field_crit":80,"field_crit_dmg":220,"field_bonus":50,"enemy_def_minus":0,
        "enemy_def_pen":0,"enemy_res_minus":0}}}),
    );
    let r = compare(q);
    assert_eq!(r["rows"][0]["value"].as_f64().unwrap(), 34583.373405312486);
    assert_eq!(r["rows"][0]["ids"], json!([1, 101, 201, 301, 401]));
}

#[test]
fn odette_stellar_conduct_accounts_for_her_capped_attack_conversion() {
    let q = search(
        "Odette",
        json!({"Odette":{"radiance_mode":1,"marvelous_splendor_stacks":6,
        "snow_swan_dream":true,"solo_dance_double":true}}),
        "DullBlade",
        json!({"name":"OdetteDefault","params":"NoConfig"}),
    );
    let r = compare(q);
    assert_eq!(r["rows"][0]["value"].as_f64().unwrap(), 60677.96044550938);
}

#[test]
fn rosaria_takes_the_log_of_positive_mixed_damage_only() {
    let q = search(
        "Rosaria",
        json!({"Rosaria":{"e_from_behind":true}}),
        "BeginnersProtector",
        json!({"name":"RosariaDefault","params":{"RosariaDefault":{"melt_rate":0.5}}}),
    );
    let r = compare(q);
    assert_eq!(r["rows"][0]["value"].as_f64().unwrap(), 9.83735865005723);
}

#[test]
fn capped_recharge_powers_can_prune_even_when_no_build_reaches_the_cap() {
    let mut q = search(
        "Aino",
        json!({"Aino":{"c6_enable":false,"full_moon":false}}),
        "WasterGreatsword",
        json!({"name":"AinoDefault","params":{"AinoDefault":{"recharge_demand":4}}}),
    );
    for (i, p) in q["inventory"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let j = (5 - i % 6) as f64;
        // Unequal rolls and different addition orders can produce distinct
        // adjacent floating-point sums. A two-piece effect is added later.
        p["sub_stats"] = json!([["Recharge", 0.0301 * j], ["Recharge", 0.0014 * j]]);
        p["set_name"] = json!(if i % 2 == 0 {
            "EmblemOfSeveredFate"
        } else {
            "NoblesseOblige"
        });
    }
    let r = compare(q);
    assert!(r["evaluated"].as_u64().unwrap() < 3888);
}

#[test]
fn cyno_stellar_e_ranks_one_enhanced_bolt_and_preserves_the_saved_combo() {
    let mut q = search(
        "Cyno",
        json!({"Cyno":{"c2_stack":4,"after_q":true,"stellar_conduct_state":true}}),
        "BeginnersProtector",
        json!({"name":"CynoStellarConduct","params":"NoConfig"}),
    );
    for item in q["inventory"].as_array_mut().unwrap() {
        if item["slot"] == "Goblet" {
            item["main_stat"] = json!(["ElectroBonus", 0.466]);
        }
    }
    let ranked = compare(q.clone());
    let winning: Vec<_> = ranked["rows"][0]["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| {
            q["inventory"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| &a["id"] == id)
                .unwrap()
                .clone()
        })
        .collect();
    q["input"]["artifacts"] = json!(winning);
    let single = execute_json(
        &json!({"operation":"hit","input":q["input"],
        "skill":{"index":11,"config":{"Cyno":{"under_judication":true}}},
        "branch":"direct_stellarconduct"})
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        ranked["rows"][0]["value"],
        single["direct_stellarconduct"]["expectation"]
    );
    // A named old preset keeps its activation, duration and reaction settings.
    q["goal"] = json!({"name":"CynoDefault","params":{"CynoDefault":{"recharge_requirement":1.3,
        "combo":0,"until_expire":false,"aggravate_rate":1,"elecharged_rate":0,"overload_rate":0,"hyperbloom_rate":0}}});
    q["input"]["artifacts"] = json!([]);
    let old = compare(q);
    assert_ne!(ranked["rows"][0]["value"], old["rows"][0]["value"]);
}

#[test]
fn alhaitham_mixed_spread_bounds_preserve_each_weight_and_tie() {
    for rate in [0., 0.3, 0.5, 1.] {
        let mut q = search(
            "Alhaitham",
            json!({"Alhaitham":{"c2_stack":0,"c4_stack":0,"c6_rate":0}}),
            "DullBlade",
            json!({"name":"AlhaithamDefault","params":{"AlhaithamDefault":{
                "charged_ratio":5,"e_ratio":5,"q_ratio":1,"spread_ratio":rate}}}),
        );
        for (i, item) in q["inventory"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            if item["slot"] == "Goblet" {
                item["main_stat"] = json!(["DendroBonus", 0.466]);
            }
            // Allow adjacent rolls and exact ties across the cutoff, while
            // changing how effective the mastery conversion is for each hit.
            let roll = [0., 1., 0., 2., 3., 4.][i % 6];
            item["sub_stats"] = json!([
                ["ATKFixed", 22.1 * roll],
                ["ElementalMastery", 18. * roll],
                ["CriticalRate", 0.012 * (4. - roll)],
                ["CriticalDamage", 0.032 * (4. - roll)]
            ]);
        }
        let result = compare(q);
        let visits = result["evaluated"].as_u64().unwrap();
        assert!(visits < 1850, "spread {rate} visited {visits}");
    }
}
