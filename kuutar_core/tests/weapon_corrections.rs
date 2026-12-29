use kuutar_core::execute_json;
use serde_json::{json, Value};

fn input(owner: &str, weapon: &str, params: Value) -> Value {
    let role = if owner == "Amber" {
        json!({"Amber":{"c6_active":false}})
    } else {
        json!("NoConfig")
    };
    json!({
        "character":{"name":owner,"level":90,"ascend":false,"constellation":0,
            "skill1":9,"skill2":9,"skill3":9,"params":role},
        "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,
            "params":{(weapon):params}},
        "artifacts":[],"buffs":[]
    })
}

fn panel(v: &Value) -> Value {
    execute_json(&json!({"operation":"panel","input":v}).to_string()).unwrap()
}

fn amount(p: &Value, source: &str, stat: &str) -> f64 {
    p["sources"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["source"] == source && v["stat"] == stat)
        .map(|v| v["amount"].as_f64().unwrap())
        .sum()
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
}

#[test]
fn bow_layers_and_hit_windows() {
    let bonus =
        |weapon, fields, stat| amount(&panel(&input("Amber", weapon, fields)), weapon, stat);
    for i in 0..=2 {
        near(
            bonus("Predator", json!({"stack":i}), "BonusNormalAttack"),
            0.1 * i as f64,
        );
    }
    let em = |stack| bonus("Cloudforged", json!({"stack":stack}), "ElementalMastery");
    near(em(2) - em(0), 80.);
    for (stack, rate, expected) in [(1, 1., 0.), (2, 0., 0.), (3, 0.5, 0.14), (3, 1., 0.28)] {
        near(
            bonus(
                "SilvershowerHeartstrings",
                json!({"stack":stack,"stack3_rate":rate}),
                "CriticalElementalBurst",
            ),
            expected,
        );
    }
    for (hit, rate, expected) in [(true, 1, 0.36), (true, 0, 0.), (false, 0, -0.10)] {
        near(
            bonus(
                "Slingshot",
                json!({"is_effect":hit,"rate":rate}),
                "BonusChargedAttack",
            ),
            expected,
        );
    }
}

#[test]
fn bow_party_and_swirl_conditions() {
    let bow = |w, p| panel(&input("Amber", w, p));
    let w = "TheFirstGreatMagic";
    near(
        amount(
            &bow(w, json!({"same_count":3,"diff_count":0})),
            w,
            "ATKPercentage",
        ),
        0.48,
    );
    let w = "AstralVulturesCrimsonPlumage";
    let p = bow(w, json!({"different_count":2,"rate":0}));
    near(amount(&p, w, "BonusChargedAttack"), 0.48);
    near(amount(&p, w, "BonusElementalBurst"), 0.24);
    near(amount(&p, w, "ATKPercentage"), 0.);
    let w = "DaybreakChronicles";
    near(
        amount(
            &bow(w, json!({"magus":true,"rate":1})),
            w,
            "BonusElementalSkill",
        ),
        0.60,
    );
    let w = "JadeVista";
    let p = bow(w, json!({"same_count":2,"diff_count":3,"rate":1}));
    near(amount(&p, w, "ElementalMastery"), 128.);
    near(amount(&p, w, "ATKPercentage"), 0.12);
}

#[test]
fn restricted_damage_categories() {
    let w = "SturdyBone";
    let p = panel(&input("Kaeya", w, json!({"rate":1})));
    near(amount(&p, w, "ATKRatioNormalAttack"), 0.16);
    near(amount(&p, w, "ATKBase"), 565.);
    let normal = |rate| {
        let request = json!({"operation":"hit","input":input("Kaeya",w,json!({"rate":rate})),
            "skill":{"index":0,"config":"NoConfig"}});
        execute_json(&request.to_string()).unwrap()["normal"]["non_critical"]
            .as_f64()
            .unwrap()
    };
    near(
        normal(1) - normal(0),
        p["atk"].as_f64().unwrap() * 0.16 * 0.45,
    );
    let p = panel(&input(
        "Kaeya",
        "PeakPatrolSong",
        json!({"stack":2,"rate":1}),
    ));
    near(p["bonus_physical"].as_f64().unwrap(), 0.);
    near(
        p["bonus_cryo"].as_f64().unwrap(),
        0.2 + p["def"].as_f64().unwrap() * 0.00008,
    );
    let w = "MountainBracingBolt";
    for (rate, expected) in [(0, 0.12), (1, 0.24)] {
        let p = panel(&input("Xiangling", w, json!({"rate":rate})));
        near(amount(&p, w, "BonusElementalSkill"), expected);
        near(amount(&p, w, "PyroBonus"), 0.);
    }
}

#[test]
fn catalyst_conversions_and_stacks() {
    let w = "CashflowSupervision";
    let p = panel(&input("Lisa", w, json!({"stack":3})));
    near(amount(&p, w, "BonusNormalAttack"), 0.48);
    near(amount(&p, w, "BonusChargedAttack"), 0.42);
    near(amount(&p, w, "SpeedNormalAttack"), 0.08);
    near(amount(&p, w, "EnhanceStellarSuperconduct"), 0.);
    let w = "RingOfYaxche";
    near(
        amount(
            &panel(&input("Lisa", w, json!({"rate":0}))),
            w,
            "BonusNormalAttack",
        ),
        0.,
    );
    let w = "FlowingPurity";
    let p = panel(&input("Lisa", w, json!({"rate1":1,"rate2":1})));
    near(
        amount(&p, w, "ElectroBonus"),
        0.08 + p["hp"].as_f64().unwrap() * 0.24 * 0.00002,
    );
    near(amount(&p, w, "PhysicalBonus"), 0.);
    let w = "AThousandFloatingDreams";
    let p = panel(&input("Lisa", w, json!({"same_count":0,"diff_count":1})));
    near(amount(&p, w, "ElectroBonus"), 0.1);
    near(amount(&p, w, "CryoBonus"), 0.);
}

#[test]
fn party_songs_share_only_matching_stats_with_the_wielder() {
    let mut v = input("Amber", "ElegyOfTheEnd", json!({"rate":1}));
    v["buffs"] = json!([
        {"name":"FreedomSworn","config":{"FreedomSworn":{"refine":2}}},
        {"name":"SongOfBrokenPines","config":{"SongOfBrokenPines":{"refine":1}}}
    ]);
    let p = panel(&v);
    let attack = ["ElegyOfTheEnd", "FreedomSworn", "SongOfBrokenPines"]
        .iter()
        .map(|n| amount(&p, n, "ATKPercentage"))
        .sum();
    near(attack, 0.25);
    near(amount(&p, "FreedomSworn", "BonusChargedAttack"), 0.20);
    near(amount(&p, "SongOfBrokenPines", "SpeedNormalAttack"), 0.12);
    near(amount(&p, "ElegyOfTheEnd", "ElementalMastery"), 160.);
}

#[test]
fn separate_donors_stack_and_the_key_cannot_feed_another_conversion() {
    let mut v = input("Kaeya", "KeyOfKhajNisut", json!({"stack":3,"rate":1}));
    for (w, stat, total) in [
        ("AThousandFloatingDreams", "ElementalMastery", 80.),
        ("XiphosMoonlight", "Recharge", 0.216),
        ("MakhairaAquamarine", "ATKFromSecondaryConversion", 144.),
        ("WanderingEvenstar", "ATKFromSecondaryConversion", 144.),
    ] {
        let fields = if w == "AThousandFloatingDreams" {
            json!({"refine":1})
        } else {
            json!({"refine":1,"em":1000})
        };
        v["buffs"] = ["first", "second", "first"]
            .iter()
            .map(|source| json!({"name":w,"source":source,"config":{(w):fields}}))
            .collect();
        let p = panel(&v);
        near(
            amount(&p, "first", stat) + amount(&p, "second", stat),
            total,
        );
    }
    v["buffs"] = json!([{"name":"KeyOfKhajNisut","source":"other","config":{"KeyOfKhajNisut":{"refine":1,"hp":40000}}}]);
    let p = panel(&v);
    near(amount(&p, "other", "ElementalMasteryExtra"), 80.);
    near(
        amount(&p, "KeyOfKhajNisut", "ElementalMasteryExtra"),
        p["hp"].as_f64().unwrap() * 0.0056,
    );
}

#[test]
fn shield_bonus_follows_the_recipient() {
    let mut donor = input("Vodyanitsa", "AngelosHeptades", json!({"shield_rate":1}));
    donor["character"]["params"] = json!({"Vodyanitsa":{"e_active":false,"song_active":false,"ordinary_mode":false,"c1_active":false,"c2_active":false,"c4_stacks":0,"on_field":true}});
    let bonus = |character, front, teammate| {
        let v = json!({"operation":"support","character":character,"artifact_effect_mode":"auto","buffs":[{"name":"ATKPercentage","source_character":teammate}],
            "sources":[{"source_id":"shield","input":donor,"triggers":{"recipientOnField":front}}]});
        let p = execute_json(&v.to_string()).unwrap();
        let report = &p["sources"][0];
        assert!(report["error"].is_null(), "{report}");
        report["automatic"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["name"] == "CustomBonus")
            .map_or(0., |b| b["config"]["CustomBonus"]["p"].as_f64().unwrap())
    };
    let full = bonus("Amber", true, "Mona");
    assert!(full > 0.);
    near(bonus("Fischl", false, "Mona"), full * 0.5);
    near(bonus("Amber", false, "Mona"), 0.);
    near(bonus("Fischl", false, "Amber"), 0.);
}
