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
fn cyno_default_bolt_uses_the_direct_stellar_expectation() {
    let x = fixture(
        "Cyno",
        "BeginnersProtector",
        json!({"Cyno":{"c2_stack":4,"after_q":true,"stellar_conduct_state":true}}),
    );
    near(score(&x, "CynoStellarConduct", Value::Null), 3610.906646897455);
    near(
        score(&x, "CynoDefault", json!({"recharge_requirement":1.3,
            "combo":0,"until_expire":false,"aggravate_rate":1,"elecharged_rate":0,
            "overload_rate":0,"hyperbloom_rate":0})),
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
        near(
            total,
            if co < 6 {
                18875.08017471079
            } else {
                24470.2378552626
            },
        );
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
    near(
        score(&x, "WriothesleyStellarConductCombo", Value::Null),
        20766.20045728157 - 2. * 1136.9127428432926,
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
