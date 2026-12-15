use kuutar_core::execute_json;
use serde_json::{json, Value};

fn panel_search(role: &str, params: Value, weapon: &str, passive: Value, metric: &str) -> Value {
    let mut inventory = Vec::new();
    for (i, (slot, stat, value)) in [
        ("Flower", "HPFixed", 4780.),
        ("Feather", "ATKFixed", 311.),
        ("Sand", "ATKPercentage", 0.466),
        ("Goblet", "HPPercentage", 0.466),
        ("Head", "CriticalDamage", 0.622),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..5 {
            inventory.push(json!({
                "id":5*i+j+1,"slot":slot,"star":5,"level":20,
                "set_name":"BlizzardStrayer","main_stat":[stat,value],
                "sub_stats":[["ElementalMastery",60-j*8],["Recharge",0.15-0.02*j as f64]]
            }));
        }
    }
    json!({"operation":"search","algorithm":"bounded","threads":1,"limit":6,"verify":false,
        "input":{"character":{"name":role,"level":90,"ascend":false,"constellation":2,
            "skill1":9,"skill2":9,"skill3":9,"params":params},
            "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,"params":passive},
            "buffs":[],"artifact_config":null,"artifacts":[],"enemy":null},
        "inventory":inventory,"goal":{"kind":"panel","metric":metric,"direction":"desc"}})
}

fn check_rank(q: &Value) -> Value {
    let mut reference = q.clone();
    reference["algorithm"] = json!("exhaustive");
    let expected = execute_json(&reference.to_string()).unwrap();
    let actual = execute_json(&q.to_string()).unwrap();
    assert_eq!(expected["evaluated"], 3125);
    assert_eq!(actual["covered"], 3125);
    assert_eq!(actual["rows"], expected["rows"]);
    assert!(actual["pruned_by_rank"].as_u64().unwrap() > 0);
    actual["rows"][0].clone()
}

fn nicole() -> Value {
    panel_search(
        "Nicole",
        json!({"Nicole":{"divine_blessing_active":true,"ascended_blessing_active":true,
            "magus_arcane_active":true,"c2_extra_atk_active":true,"c2_res_minus_active":true,
            "c4_atk_buff_ratio":1,"c6_def_ignore_active":true}}),
        "WanderingEvenstar",
        json!({"WanderingEvenstar":{"rate":1}}),
        "atk",
    )
}

#[test]
fn nicole_reads_the_weapon_grant_before_adding_her_two_flat_grants() {
    let best = check_rank(&nicole());
    // 852.03 × 1.754 + 311 + 465 × 0.24 = 1917.06062 before the
    // 15% blessing. The two flat 300 grants do not feed back into E.
    assert_eq!(best["ids"], json!([1, 6, 11, 16, 21]));
    assert_eq!(best["value"], 2804.619713);
}

#[test]
fn signed_weapon_rates_reverse_the_best_rolls_and_keep_real_errors_visible() {
    let mut q = nicole();
    q["input"]["weapon"]["params"]["WanderingEvenstar"]["rate"] = json!(-3.);
    assert_eq!(check_rank(&q)["ids"], json!([5, 10, 15, 20, 25]));
    q["goal"]["direction"] = json!("asc");
    assert_eq!(check_rank(&q)["ids"], json!([1, 6, 11, 16, 21]));

    // Only the last circlet overflows. Its error must keep the ids of the
    // first failing real build, even after the ranking heap is full.
    q["input"]["weapon"]["params"]["WanderingEvenstar"]["rate"] = json!(1e158);
    q["inventory"][24]["sub_stats"] = json!([["ElementalMastery", 1e154]]);
    for algorithm in ["bounded", "exhaustive"] {
        q["algorithm"] = json!(algorithm);
        let error = execute_json(&q.to_string()).unwrap_err();
        assert_eq!(error.stage, "panel");
        assert_eq!(error.field, "candidate[1, 6, 11, 16, 25].stats[7]");
        assert_eq!(error.reason, "non-finite attribute");
    }
}

#[test]
fn royal_crit_keeps_the_interior_optimum_when_rates_span_both_clamps() {
    let mut q = nicole();
    q["input"]["weapon"]["name"] = json!("RoyalGrimoire");
    q["input"]["weapon"]["params"] = json!("NoConfig");
    q["goal"] = json!({"name":"PyroDamage","params":{"PyroDamage":{"t":0,"skill":0,"method":0}}});
    for (i, item) in q["inventory"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let j = i % 5;
        let rate = [-0.07, 0., 0.035, 0.105, 0.21][j];
        item["sub_stats"] = json!([
            ["CriticalRate", rate],
            ["ATKPercentage", 0.1 - j as f64 * 0.01]
        ]);
    }
    assert_eq!(check_rank(&q)["ids"], json!([4, 10, 15, 20, 25]));
}

#[test]
fn secondary_attack_changes_the_panel_but_not_the_convertible_attack() {
    let mut odette = panel_search(
        "Odette",
        json!({"Odette":{"radiance_mode":1,"marvelous_splendor_stacks":6,
            "snow_swan_dream":true,"solo_dance_double":true}}),
        "PrimordialJadeCutter",
        json!("NoConfig"),
        "atk",
    );
    for (i, item) in odette["inventory"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        item["sub_stats"]
            .as_array_mut()
            .unwrap()
            .push(json!(["HPFixed", 20 * (i % 5 + 1)]));
    }
    // Increasing HP increases total ATK, so the last id at every slot wins.
    let best = check_rank(&odette);
    assert_eq!(best["ids"], json!([5, 10, 15, 20, 25]));
    assert_eq!(best["value"], 2287.615252);

    let mut traveler = odette;
    traveler["input"]["character"]["name"] = json!("AetherCryo");
    traveler["input"]["character"]["params"] =
        json!({"AetherCryo":{"cold_glow_stacks":8,"radiance_mode":1,"c2_em_state":2}});
    traveler["goal"]["metric"] = json!("elemental_mastery");
    // 420 convertible EM plus 8% of 1597.324 ATK excluding Jade Cutter.
    let best = check_rank(&traveler);
    assert_eq!(best["ids"], json!([1, 6, 11, 16, 21]));
    assert_eq!(best["value"], 547.78592);

    // At 2^63 a rounded addition of 1597.324 gives a difference of
    // 2048. At 2^65 it gives zero. Neither end is the EM maximum.
    let secondary = [
        0.,
        2_f64.powi(60),
        2_f64.powi(61),
        2_f64.powi(63),
        2_f64.powi(65),
    ];
    for (i, item) in traveler["inventory"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        item["sub_stats"] = json!([["ElementalMastery", 60]]);
        if i >= 20 {
            item["sub_stats"]
                .as_array_mut()
                .unwrap()
                .push(json!(["HPFixed", secondary[i - 20] / 0.012]));
        }
    }
    let best = check_rank(&traveler);
    assert_eq!(best["ids"], json!([1, 6, 11, 16, 24]));
    assert_eq!(best["value"], 580.);

    let danica = panel_search(
        "Danica",
        json!({"Danica":{"form":1,"radiance":true,"ode":2,"burst_active":true,
            "cleaning_stacks":0,"order":false}}),
        "MakhairaAquamarine",
        json!({"MakhairaAquamarine":{"rate":1}}),
        "atk",
    );
    assert_eq!(check_rank(&danica)["value"], 2470.8456);
}
