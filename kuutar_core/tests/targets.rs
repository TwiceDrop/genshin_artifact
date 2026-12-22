use kuutar_core::execute_json;
use serde_json::{json, Value};

fn fixture(name: &str, weapon: &str, config: Value) -> Value {
    let gear:Vec<_>=["Flower","Feather","Sand","Goblet","Head"].iter().enumerate().map(|(i,slot)|{
        let main=match i {0=>json!(["HPFixed",4780]),1=>json!(["ATKFixed",311]),_=>json!(["ATKPercentage",0.466])};
        json!({"id":i+1,"set_name":"GladiatorsFinale","slot":slot,"level":20,"star":5,"main_stat":main,
          "sub_stats":[["Recharge",0.2],["ElementalMastery",20]]})
    }).collect();
    json!({"character":{"name":name,"level":90,"ascend":false,"constellation":0,"skill1":9,"skill2":9,"skill3":9,"params":config},
        "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,"params":"NoConfig"},"artifacts":gear,"buffs":[]})
}
fn run(q: Value) -> Value {
    execute_json(&q.to_string()).unwrap()
}
fn score(x: &Value, n: &str, p: Value) -> f64 {
    let params = if p.is_null() {
        json!("NoConfig")
    } else {
        json!({(n):p})
    };
    run(json!({"operation":"score","input":x,"goal":{"name":n,"params":params,"use_dsl":false,"dsl_source":""}}))["value"].as_f64().unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} != {b}");
}

#[test]
fn preview_source_scores_the_same_as_the_saved_goal() {
    let input = fixture(
        "Cyno",
        "BeginnersProtector",
        json!({"Cyno":{"c2_stack":4,"after_q":true,"stellar_conduct_state":true}}),
    );
    let goal = json!({"name":"CynoStellarConduct","params":"NoConfig"});
    let source = run(json!({"operation":"target_source","input":input,"goal":goal}));
    let explicit = run(json!({"operation":"score","input":input,"source":source}));
    assert_eq!(
        explicit["value"],
        run(json!({"operation":"score","input":input,"goal":goal}))["value"]
    );
}

#[test]
fn torrents_support_only_boosts_the_active_recipients_stellar_conduct() {
    let mut x = fixture(
        "Cyno",
        "BeginnersProtector",
        json!({"Cyno":{"c2_stack":4,"after_q":true,"stellar_conduct_state":true}}),
    );
    let hit = |x: &Value| single(x, 11, json!({"Cyno":{"under_judication":true}}), "direct_stellarconduct");
    let base = hit(&x);
    let bare = score(&x, "CynoStellarConduct", Value::Null);
    for (rank, strong, front, bonus) in [
        (1, false, true, 0.20),
        (1, true, true, 0.40),
        (3, false, true, 0.30),
        (5, false, true, 0.40),
        (5, true, true, 0.80),
        (5, true, false, 0.0),
    ] {
        x["team_effects"] = json!({"recipient_on_field":front});
        x["buffs"] = json!([{"name":"TorrentsOfSpringSupport","config":{
            "TorrentsOfSpringSupport":{"refine":rank,"stellar_hit":strong}
        }}]);
        let h = hit(&x);
        assert_eq!(h["panel"]["atk"], base["panel"]["atk"]);
        near(h["detail"]["modifiers"]["reaction_bonus"].as_f64().unwrap(), bonus);
        let value = score(&x, "CynoStellarConduct", Value::Null);
        near(value, h["direct_stellarconduct"]["expectation"].as_f64().unwrap());
        assert_eq!(value > bare, front);
    }
    let mut anemo = fixture("Sandrone", "WasterGreatsword", json!({"Sandrone":{
        "stellar_base_active":true,"em_conversion_active":true,"c1_team_stellar":true,"c6_elevate_active":true
    }}));
    let ray = |x: &Value| single(x, 18, json!("NoConfig"), "direct_stellarswirl")["direct_stellarswirl"].clone();
    let original = ray(&anemo);
    anemo["buffs"] = x["buffs"].clone();
    assert_eq!(ray(&anemo), original);
}

#[test]
fn cyno_default_bolt_uses_the_direct_stellar_expectation() {
    let x = fixture(
        "Cyno",
        "BeginnersProtector",
        json!({"Cyno":{"c2_stack":4,"after_q":true,"stellar_conduct_state":true}}),
    );
    near(
        score(&x, "CynoStellarConduct", Value::Null),
        3610.906646897455 * (2. * 1607.734 + 1200.) / (0.8 * 1607.734 + 1200.),
    );
    near(
        score(
            &x,
            "CynoDefault",
            json!({"recharge_requirement":1.3,
            "combo":0,"until_expire":false,"aggravate_rate":1,"elecharged_rate":0,
            "overload_rate":0,"hyperbloom_rate":0}),
        ),
        113714.3764704912,
    );
}

#[test]
fn wriothesley_has_two_ice_cones_only_in_an_active_c6_combo() {
    let mut x = fixture(
        "Wriothesley",
        "ApprenticesNotes",
        json!({"Wriothesley":{"talent2_stack":4,"stellar_conduct_state":true}}),
    );
    for co in 0..=6 {
        x["character"]["constellation"] = json!(co);
        let total = score(&x, "WriothesleyStellarConductCombo", Value::Null);
        let mut expected = 0.;
        for i in [0, 1, 3, 3, 12, 13, 15, 17, 18] {
            if i >= 17 && co < 6 {
                continue;
            }
            let branch = if i < 12 {
                "normal"
            } else {
                "direct_stellarconduct"
            };
            let hit = single(
                &x,
                i,
                json!({"Wriothesley":{"under_chilling_penalty":true,"c1_active":i==15 && co>=1}}),
                branch,
            );
            expected += hit[branch]["expectation"].as_f64().unwrap();
        }
        near(total, expected);
        if co == 0 {
            near(total, 18875.08017471079);
        }
        for i in [17, 18] {
            let h = run(
                json!({"operation":"hit","input":x,"skill":{"index":i,"config":{"Wriothesley":{"under_chilling_penalty":true}}},"branch":"direct_stellarconduct"}),
            );
            near(
                h["direct_stellarconduct"]["expectation"].as_f64().unwrap(),
                1402.192382840061,
            );
        }
    }
    x["character"]["params"]["Wriothesley"]["stellar_conduct_state"] = json!(false);
    let inactive = score(&x, "WriothesleyStellarConductCombo", Value::Null);
    x["character"]["constellation"] = json!(5);
    near(
        inactive,
        score(&x, "WriothesleyStellarConductCombo", Value::Null),
    );
}

#[test]
fn alhaitham_weights_each_hit_once_at_zero_half_and_full_spread() {
    let x = fixture(
        "Alhaitham",
        "DullBlade",
        json!({"Alhaitham":{"c2_stack":0,"c4_stack":0,"c6_rate":0}}),
    );
    let mut base = 0.;
    let mut spread = 0.;
    for (idx, count) in [(6, 10.), (12, 5.), (15, 1.)] {
        for (total, b) in [(&mut base, "normal"), (&mut spread, "spread")] {
            let h = run(
                json!({"operation":"hit","input":x,"skill":{"index":idx,"config":{"Alhaitham":{"under_e":true}}},"branch":b}),
            );
            *total += count * h[b]["expectation"].as_f64().unwrap();
        }
    }
    near(base + spread, 63786.30042994974);
    for rate in [0., 0.5, 1.] {
        let score = score(
            &x,
            "AlhaithamDefault",
            json!({"charged_ratio":5,"e_ratio":5,"q_ratio":1,"spread_ratio":rate}),
        );
        near(score, (1. - rate) * base + rate * spread);
    }
}

#[test]
fn yae_twelve_seconds_include_up_to_forty_eight_hyperblooms() {
    let x = fixture(
        "YaeMiko",
        "ApprenticesNotes",
        json!({"YaeMiko":{"stellar_conduct_state":true,"sakura_level":4}}),
    );
    let extra = run(json!({"operation":"transformative","input":x}))["hyperbloom"]
        .as_f64()
        .unwrap();
    let total = |rate: f64| {
        score(
            &x,
            "YaeMikoDefault",
            json!({"recharge_requirement":1,"combo":0,"aggravate_rate":1,"hyperbloom_rate":rate}),
        )
    };
    near(total(0.), 25117.900592193066);
    near(total(0.5) - total(0.), 24. * extra);
    near(total(1.) - total(0.), 48. * extra);
    near(total(4.) - total(0.), 48. * extra);
}

fn single(x: &Value, index: usize, options: Value, branch: &str) -> Value {
    run(
        json!({"operation":"hit","input":x,"skill":{"index":index,"config":options},"branch":branch}),
    )
}

#[test]
fn venti_c2_triples_tap_only_and_ignores_levitation() {
    let mut x = fixture("Venti", "HuntersBow", json!("NoConfig"));
    x["character"]["constellation"] = json!(2);
    x["buffs"] = json!([{"name":"VentiC2","config":{"VentiC2":{"levitating":false}}}]);
    let tap = single(&x, 15, json!("NoConfig"), "normal");
    near(tap["detail"]["resistance"].as_f64().unwrap(), 1.07);
    let boosted = json!({"Venti":{"wind_active":true}});
    for (i, factor) in [(15, 3.), (16, 1.)] {
        let h = single(&x, i, boosted.clone(), "normal");
        let base = single(&x, i, json!("NoConfig"), "normal");
        near(
            h["detail"]["scaling"].as_f64().unwrap(),
            factor * base["detail"]["scaling"].as_f64().unwrap(),
        );
    }
}

#[test]
fn albedo_c2_is_a_separate_blossom_and_c6_excludes_the_initial_hit() {
    let mut a = fixture(
        "Albedo",
        "DullBlade",
        json!({"Albedo":{"magus":true,"fatal_count":4,"c6_rate":1}}),
    );
    a["character"]["constellation"] = json!(5);
    let q = single(&a, 12, json!("NoConfig"), "normal");
    let flower = single(&a, 13, json!("NoConfig"), "normal");
    let defense = q["panel"]["def"].as_f64().unwrap();
    near(
        single(&a, 14, json!("NoConfig"), "normal")["detail"]["scaling"]
            .as_f64()
            .unwrap(),
        3. * defense,
    );
    let dsl = run(
        json!({"operation":"dsl","input":a,"source":"dmg h = Albedo.C2FatalBlossom\nresult = h.normal.e * 3"}),
    );
    near(
        dsl["result"].as_f64().unwrap(),
        3. * single(&a, 14, json!("NoConfig"), "normal")["normal"]["expectation"]
            .as_f64()
            .unwrap(),
    );
    a["character"]["constellation"] = json!(6);
    for (i, h, extra) in [(12, q, 0.), (13, flower, 2.5)] {
        near(
            single(&a, i, json!("NoConfig"), "normal")["detail"]["scaling"]
                .as_f64()
                .unwrap(),
            h["detail"]["scaling"].as_f64().unwrap() + extra * defense,
        );
    }
}

#[test]
fn cyno_bolt_uses_separate_stacks_and_one_active_source() {
    let mut x = fixture(
        "Cyno",
        "BeginnersProtector",
        json!({"Cyno":{"c2_stack":4,"after_q":true,"stellar_conduct_state":true}}),
    );
    x["character"]["constellation"] = json!(2);
    let h = single(&x, 11, json!("NoConfig"), "direct_stellarconduct");
    near(
        h["detail"]["scaling"].as_f64().unwrap(),
        2. * h["panel"]["atk"].as_f64().unwrap() + 2400.,
    );
    near(
        h["detail"]["modifiers"]["reaction_bonus"].as_f64().unwrap(),
        0.64,
    );
    x["character"]["params"]["Cyno"]["c2_stellar_stack"] = json!(5);
    for (lock, bonus) in [(true, 0.8), (false, 0.32)] {
        x["buffs"] = json!([{"name":"CynoC2StellarConduct","config":{"CynoC2StellarConduct":{"stack":2,"effect_active":true}},"lock":lock}]);
        near(
            single(&x, 11, json!("NoConfig"), "direct_stellarconduct")["detail"]["modifiers"]
                ["reaction_bonus"]
                .as_f64()
                .unwrap(),
            bonus,
        );
    }
}

#[test]
fn wriothesley_stellar_and_ordinary_bonuses_are_exclusive() {
    let mut w = fixture(
        "Wriothesley",
        "ApprenticesNotes",
        json!({"Wriothesley":{"talent2_stack":5,"stellar_conduct_state":true}}),
    );
    let opt = json!({"Wriothesley":{"under_chilling_penalty":true}});
    let base = single(&w, 0, opt.clone(), "normal");
    w["character"]["constellation"] = json!(6);
    let h = single(&w, 0, opt, "normal");
    near(
        h["detail"]["scaling"].as_f64().unwrap(),
        base["detail"]["scaling"].as_f64().unwrap(),
    );
    near(h["detail"]["critical_rate"].as_f64().unwrap(), 0.15);
    near(h["detail"]["critical_damage"].as_f64().unwrap(), 1.684);
    let unbuffed = single(&w, 13, json!("NoConfig"), "direct_stellarconduct");
    near(
        unbuffed["detail"]["modifiers"]["reaction_bonus"]
            .as_f64()
            .unwrap(),
        0.3,
    );
    for i in [13, 15] {
        let h = single(
            &w,
            i,
            json!({"Wriothesley":{"c1_active":true}}),
            "direct_stellarconduct",
        );
        near(
            h["detail"]["modifiers"]["reaction_bonus"].as_f64().unwrap(),
            0.8,
        );
    }
}

#[test]
fn mona_c1_increases_lunar_charged_and_crystallize() {
    for (role, weapon, i, b) in [
        ("Flins", "BeginnersProtector", 17, "direct_moonelectro"),
        ("Zibai", "DullBlade", 13, "direct_mooncrystallize"),
    ] {
        let mut x = fixture(role, weapon, json!("NoConfig"));
        let bonus = |v: &Value| {
            single(v, i, json!("NoConfig"), b)["detail"]["modifiers"]["reaction_bonus"]
                .as_f64()
                .unwrap()
        };
        let base = bonus(&x);
        for (off, extra) in [(false, 0.15), (true, 0.24)] {
            x["buffs"] = json!([{"name":"MonaC1","config":{"MonaC1":{"off_field":off}}}]);
            near(bonus(&x), base + extra);
        }
    }
}

#[test]
fn fischl_coordinated_bonus_requires_c6() {
    let mut f = fixture(
        "Fischl",
        "HuntersBow",
        json!({"Fischl":{"magus":true,"coordinated_attack_rate":1,"electro_charged_rate":1}}),
    );
    for (co, em) in [(5, 190.), (6, 280.)] {
        f["character"]["constellation"] = json!(co);
        near(
            single(&f, 10, json!("NoConfig"), "normal")["panel"]["elemental_mastery"]
                .as_f64()
                .unwrap(),
            em,
        );
    }
}
