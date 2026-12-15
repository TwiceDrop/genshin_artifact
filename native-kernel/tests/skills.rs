use mona_native::execute_json;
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
