use kuutar_core::execute_json;
use serde_json::{json, Value};

fn sample(name: &str, w: &str, params: Value) -> Value {
    json!({"character":{"name":name,"level":90,"ascend":false,"constellation":0,"skill1":9,"skill2":9,"skill3":9,"params":params},
        "weapon":{"name":w,"level":90,"ascend":false,"refine":1,"params":"NoConfig"},"artifacts":[],"buffs":[]})
}
fn run(q: Value) -> Value {
    execute_json(&q.to_string()).unwrap()
}
fn close(x: &Value, y: f64) {
    assert!((x.as_f64().unwrap() - y).abs() < 1e-8, "{x} != {y}");
}

// Old presets can carry a second, conflicting copy of each slider in params.
fn slider_hit(input: &Value, index: usize, config: Value, branch: &str) -> Value {
    run(
        json!({"operation":"hit","input":input,"skill":{"index":index,"config":config},"branch":branch}),
    )
}

#[test]
fn nicole_skill_slider_includes_zero() {
    let mut input = sample(
        "Nicole",
        "ApprenticesNotes",
        json!({"Nicole":{"c4_atk_buff_ratio":1}}),
    );
    input["character"]["constellation"] = json!(4);
    for rate in [0., 0.5, 1.] {
        let hit = slider_hit(
            &input,
            0,
            json!({"Nicole":{"c4_atk_buff_ratio":rate}}),
            "normal",
        );
        close(
            &hit["detail"]["scaling"],
            hit["panel"]["atk"].as_f64().unwrap() * (0.6332 + 0.7 * rate),
        );
    }
}

#[test]
fn chasca_skill_sliders_can_decrease_independently() {
    let mut input = sample(
        "Chasca",
        "HuntersBow",
        json!({"Chasca":{"element_count":3,"c6_rate":1}}),
    );
    input["character"]["constellation"] = json!(6);
    for (count, rate, bonus, cd) in [(0, 0.5, 0., 1.1), (1, 0., 0.15, 0.5), (3, 1., 0.65, 1.7)] {
        let hit = slider_hit(
            &input,
            12,
            json!({"Chasca":{"element_count":count,"c6_rate":rate}}),
            "normal",
        );
        close(&hit["detail"]["bonus"], bonus);
        close(&hit["detail"]["critical_damage"], cd);
    }
}

#[test]
fn zibai_skill_slider_includes_zero() {
    let mut input = sample("Zibai", "DullBlade", json!({"Zibai":{"c1_rate":1}}));
    input["character"]["constellation"] = json!(1);
    for rate in [0., 0.5, 1.] {
        let hit = slider_hit(
            &input,
            15,
            json!({"Zibai":{"c1_rate":rate}}),
            "direct_mooncrystallize",
        );
        close(&hit["detail"]["skill_bonus"], 2.2 * rate);
    }
}

#[test]
fn linnea_skill_sliders_separate_record_coverage_from_mega_consumption() {
    let mut input = sample(
        "Linnea",
        "HuntersBow",
        json!({"Linnea":{
            "c1_record_mooncrystallize_rate":1,"c1_record_mega_layers":5,"c4_mode":0
        }}),
    );
    for (co, index, rate, layers, ratio) in [
        (1, 9, 0., 5, 0.),
        (1, 9, 0.5, 0, 0.375),
        (6, 9, 1., 0, 2.25),
        (1, 10, 1., 0, 0.),
        (1, 10, 0., 2, 3.),
        (6, 10, 1., 5, 22.5),
    ] {
        input["character"]["constellation"] = json!(co);
        let hit = slider_hit(
            &input,
            index,
            json!({"Linnea":{
                "c1_record_mooncrystallize_rate":rate,"c1_record_mega_layers":layers
            }}),
            "direct_mooncrystallize",
        );
        close(&hit["detail"]["modifiers"]["flat"], 906.89 * ratio);
    }
}

#[test]
fn mona_recharge_is_candidate_dependent_and_used_by_all_five_entrances() {
    let input = sample("Mona", "ApprenticesNotes", json!("NoConfig"));
    let expected = 472. * 7.9632 * 1.264 * 0.45 * 1.025;
    let panel = run(json!({"operation":"panel","input":input}));
    close(&panel["bonus_hydro"], 0.264);
    let hit =
        run(json!({"operation":"hit","input":input,"skill":{"index":10,"config":"NoConfig"}}));
    close(&hit["normal"]["expectation"], expected);
    let source = "dmg h = Mona.Q1\nresult = h.normal.e";
    close(
        &run(json!({"operation":"dsl","input":input,"source":source}))["result"],
        expected,
    );
    let inventory:Vec<_>=["Flower","Feather","Sand","Goblet","Head"].iter().enumerate().map(|(i,slot)|
        json!({"id":i,"slot":slot,"set_name":(["Adventurer","LuckyDog","TravelingDoctor","Berserker","Instructor"][i]),
        "level":0,"star":3,"main_stat":["Recharge",0.02],"sub_stats":[]})).collect();
    let search = run(
        json!({"operation":"search","input":input,"source":source,"inventory":inventory,"limit":1,"verify":true}),
    );
    close(&search["rows"][0]["value"], expected / 1.264 * 1.284);
    let gain = run(
        json!({"operation":"gain","input":input,"source":source,"stat":"Recharge","step":0.1,"count":1}),
    );
    close(&gain["points"][0]["delta"], expected / 1.264 * 0.02);
}

#[test]
fn diona_second_constellation_adds_one_skill_bonus_and_one_shield_factor() {
    let mut input = sample(
        "Diona",
        "HuntersBow",
        json!({"Diona":{"hp_below_50":false}}),
    );
    for co in [1, 2] {
        input["character"]["constellation"] = json!(co);
        let paws = |index, hold| {
            run(
                json!({"operation":"hit","input":input,"skill":{"index":index,"config":{"Diona":{"hold":hold}}}}),
            )
        };
        let bonus = if co == 2 { 0.15 } else { 0. };
        let damage = 397. * 0.7546 * (1. + 0.24 + bonus) * 0.45;
        for hold in [0, 1] {
            close(&paws(10, hold)["normal"]["non_critical"], damage);
            let shield =
                (9570. * 0.1296 + 1524.) * (1. + bonus) * if hold == 1 { 1.75 } else { 1. };
            close(&paws(11, hold)["normal"]["expectation"], shield);
        }
    }
}

#[test]
fn held_paws_and_healing_are_separate_from_ordinary_hit_modifiers() {
    let mut input = sample(
        "Diona",
        "HuntersBow",
        json!({"Diona":{"hp_below_50":false}}),
    );
    input["buffs"] = json!([{"name":"IndependentDamageMultiplier","config":{"IndependentDamageMultiplier":{"p":175}}}]);
    let shield = run(
        json!({"operation":"hit","input":input,"skill":{"index":11,"config":{"Diona":{"hold":1}}}}),
    );
    close(
        &shield["normal"]["expectation"],
        (9570. * 0.1296 + 1524.) * 1.75,
    );
    let linnea = sample(
        "Linnea",
        "HuntersBow",
        json!({"Linnea":{"talent1_enabled":true,"talent2_mode":2,"talent3_enabled":true,"c1_record_mooncrystallize_rate":1,"c1_record_mega_layers":5,"c2_geo_hydro_crit_damage_rate":1,"c2_mega_crit_damage_rate":1,"c4_mode":1,"c4_rate":1,"c6_full_moon":true}}),
    );
    let heal =
        run(json!({"operation":"hit","input":linnea,"skill":{"index":11,"config":"NoConfig"}}));
    close(&heal["normal"]["expectation"], 906.89 * 2.88 + 1694.95);
}

#[test]
fn zibai_kick_flat_is_after_the_lunar_body() {
    let input = sample(
        "Zibai",
        "DullBlade",
        json!({"Zibai":{"interval_mode":true,"talent1_enabled":true,"other_geo":2,"hydro":1,"kick2_rate":1,"c1_rate":1,"c2_talent2_rate":1,"c4_rate":1,"c6_light_excess":30}}),
    );
    let result = run(
        json!({"operation":"hit","input":input,"skill":{"index":15,"config":"NoConfig"},"branch":"direct_mooncrystallize"}),
    );
    let def = 1244.1;
    let expected =
        (def * 2.5374 * 1.6 * (1. + def * 0.00007) * (1. + 360. / 2060.) + 0.6 * def) * 0.9;
    close(&result["direct_mooncrystallize"]["non_critical"], expected);
}

#[test]
fn aino_vaporize_includes_convertible_and_extra_mastery() {
    let mut input = sample(
        "Aino",
        "WasterGreatsword",
        json!({"Aino":{"c6_enable":false,"full_moon":false}}),
    );
    input["buffs"] = json!([{"name":"ElementalMastery","config":{"ElementalMastery":{"value":187}}},{"name":"NahidaTalent1","config":{"NahidaTalent1":{"max_em":836}}}]);
    let normal = 529.48 * 1.1808 * 0.45 * 1.025;
    let mastery = 187. + 209.;
    let expected = normal * 2. * (1. + 25. * mastery / (9. * (1400. + mastery)));
    let hit = run(
        json!({"operation":"hit","input":input,"skill":{"index":8,"config":"NoConfig"},"branch":"vaporize"}),
    );
    close(&hit["vaporize"]["expectation"], expected);
    let dsl = run(json!({"operation":"dsl","input":input,"source":"dmg h=Aino.E1\nresult=h.v.e"}));
    close(&dsl["result"], expected);
}

#[test]
fn electro_amulet_uses_recharge_before_its_own_flat_bonus() {
    for name in ["AetherElectro", "LumineElectro"] {
        let mut input = sample(
            name,
            "DullBlade",
            json!({(name):{"amulet_active":true,"c2_active":false}}),
        );
        input["buffs"] = json!([{"name":"Recharge","config":{"Recharge":{"p":50}}}]);
        close(
            &run(json!({"operation":"panel","input":input}))["recharge"],
            1.85,
        );
        input["character"]["params"][name]["amulet_active"] = json!(false);
        close(
            &run(json!({"operation":"panel","input":input}))["recharge"],
            1.5,
        );
        input["character"]["level"] = json!(20);
        input["character"]["params"][name]["amulet_active"] = json!(true);
        close(
            &run(json!({"operation":"panel","input":input}))["recharge"],
            1.7,
        );
    }
}

#[test]
fn hydro_hp_threshold_has_no_unsigned_underflow() {
    for (hp, bonus) in [
        (1, 0.),
        (29, 0.),
        (30, 0.),
        (50, 0.12),
        (80, 0.3),
        (100, 0.3),
    ] {
        let input = sample(
            "Neuvillette",
            "ApprenticesNotes",
            json!({"Neuvillette":{"current_hp":hp}}),
        );
        close(
            &run(json!({"operation":"panel","input":input}))["bonus_hydro"],
            bonus,
        );
    }
}

#[test]
fn traveler_resonance_stacks_distinct_elements_and_resolves_model_alias() {
    let mut x = sample("LumineAnemo", "DullBlade", json!("NoConfig"));
    let before = run(json!({"operation":"panel","input":x}));
    x["character"]["resonated_elements"] =
        json!(["Pyro", "Hydro", "Cryo", "Anemo", "Geo", "Electro", "Dendro", "Pyro"]);
    let after = run(json!({"operation":"panel","input":x}));
    for (key, delta) in [
        ("atk", 79.4),
        ("hp", 2175.),
        ("def", 136.6),
        ("critical", 0.1),
        ("critical_damage", 0.2),
        ("recharge", 0.2),
        ("elemental_mastery", 60.),
    ] {
        close(&after[key], before[key].as_f64().unwrap() + delta);
    }
    let source = "dmg a=AetherAnemo.Normal1\ndmg b=LumineAnemo.Normal1\nresult=a.n.e-b.n.e";
    close(
        &run(json!({"operation":"dsl","input":x,"source":source}))["result"],
        0.,
    );
}

#[test]
fn infusion_precedes_reaction_and_resistance_and_is_local_to_the_hit() {
    let mut input = sample("Kaeya", "DullBlade", json!("NoConfig"));
    input["enemy"] = json!({"pyro_res":0.25,"physical_res":0.15,"cryo_res":0.1});
    let skill = json!({"index":0,"config":"NoConfig"});
    let infused = run(
        json!({"operation":"hit","input":input,"skill":skill,"infusion":"Pyro","branch":"melt"}),
    );
    let plain = run(json!({"operation":"hit","input":input,"skill":skill}));
    let skill_hit = run(
        json!({"operation":"hit","input":input,"skill":{"index":10,"config":"NoConfig"},"infusion":"Pyro"}),
    );
    assert_eq!(infused["element"], "Pyro");
    assert_eq!(plain["element"], "Physical");
    assert_eq!(skill_hit["element"], "Cryo");
    let normal = plain["normal"]["expectation"].as_f64().unwrap();
    close(&infused["melt"]["expectation"], normal * 0.75 / 0.85 * 2.);
    let source="state naked={buffs:[]}\ndmg a=Kaeya.Normal1({fumo:\"Pyro\"}) @naked\ndmg b=Kaeya.Normal1\nresult=a.m.e+b.n.e";
    close(
        &run(json!({"operation":"dsl","input":input,"source":source}))["result"],
        normal * (1. + 0.75 / 0.85 * 2.),
    );
}
