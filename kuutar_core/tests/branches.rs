use kuutar_core::execute_json;
use serde_json::{json, Value};

// Reuse the synthetic inputs from issue 01. No old result or ranking is an oracle.
fn sample(case: usize, build: usize) -> (Value, Value, Value) {
    let snapshot: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/observations.json"
    ))
    .unwrap();
    let bag: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/single.json"
    ))
    .unwrap();
    let row = &snapshot["branches"][case];
    let mut input = json!({});
    for key in ["character", "weapon", "artifact_config", "enemy", "buffs"] {
        input[key] = row[key].clone();
    }
    input["artifacts"] = bag["builds"][build]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| {
            bag["inventory"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["id"] == *id)
                .unwrap()
                .clone()
        })
        .collect();
    (input, row.clone(), bag["inventory"].clone())
}

fn request(body: Value) -> Value {
    execute_json(&body.to_string()).unwrap()
}

fn near(value: &Value, expected: f64) {
    let actual = value.as_f64().unwrap();
    assert!(
        (actual - expected).abs() <= 1e-9 * expected.abs().max(1.),
        "{actual} vs {expected}"
    );
}

fn hit(input: &Value, case: &Value) -> Value {
    request(
        json!({"operation":"hit","input":input,"skill":case["skill"],"branch":case["reaction"]}),
    )
}

fn expect_preview(input: &Value, case: &Value, expected: f64) {
    for source in [&case["source"], &case["stateSource"]] {
        let preview = request(json!({"operation":"dsl","input":input,"source":source}));
        near(&preview["result"], expected);
    }
}

#[test]
fn treatment_recomputes_mastery_in_both_dsl_forms_and_every_sands_candidate() {
    for (case, base, per_sand, rate, fixed) in [
        (0, 96., 187., 0.3629, 105.93),
        (1, 126.5, 205.7, 2.3501, 692.11),
        (2, 126.5, 205.7, 2.66, 0.),
    ] {
        for build in 0..2 {
            let (input, row, items) = sample(case, build);
            let em = base + per_sand * build as f64;
            let expected = em * rate + fixed;
            let h = hit(&input, &row);
            near(&h["panel"]["elemental_mastery"], em);
            for field in ["expectation", "critical", "non_critical"] {
                near(&h["normal"][field], expected);
            }
            expect_preview(&input, &row, expected);
            let gain = request(
                json!({"operation":"gain","input":input,"source":row["source"],
                "stat":"ElementalMastery","step":23.,"count":1}),
            );
            near(&gain["points"][0]["delta"], 23. * rate * per_sand / 187.);
            if build == 0 {
                let best = request(json!({"operation":"search","input":input,"inventory":items,
                    "source":row["source"],"limit":2,"verify":true}));
                assert_eq!(best["rows"][0]["ids"][2], 6);
                near(&best["rows"][0]["value"], (base + per_sand) * rate + fixed);
                near(&best["rows"][1]["value"], expected);
            }
        }
    }
}

#[test]
fn healing_keeps_fixed_and_earned_mastery_separate_and_rejects_locked_c4() {
    let (mut input, mut row, _) = sample(0, 0);
    input["buffs"] = json!([
        {"name":"IndependentDamageMultiplier","config":{"IndependentDamageMultiplier":{"p":0}}},
        {"name":"HealingBonus","config":{"HealingBonus":{"p":35}}}
    ]);
    input["character"]["constellation"] = json!(4);
    input["character"]["skill2"] = json!(0);
    input["character"]["params"]["Ifa"]["c4_active"] = json!(true);
    input["character"]["params"]["Ifa"]["p3_active"] = json!(true);
    near(
        &hit(&input, &row)["normal"]["expectation"],
        ((96. + 80. + 100.) * 0.2016 + 48.15) * 1.35,
    );
    let (mut mizuki, case, _) = sample(1, 0);
    mizuki["character"]["skill3"] = json!(14);
    mizuki["character"]["params"]["YumemizukiMizuki"]["talent2_rate"] = json!(0.5);
    mizuki["buffs"] = json!([{"name":"NahidaTalent1","config":{"NahidaTalent1":{"max_em":1000}}}]);
    let heal = hit(&mizuki, &case);
    near(
        &heal["panel"]["elemental_mastery"],
        (115. + 50.) * 1.1 + 250.,
    );
    near(&heal["normal"]["expectation"], 431.5 * 3.1008 + 993.61);
    row["skill"]["index"] = json!(13);
    let err =
        execute_json(&json!({"operation":"hit","input":mizuki,"skill":row["skill"]}).to_string())
            .unwrap_err();
    assert!(err.to_string().contains("C4ExtraHeal"));
}

fn bloom(em: f64, ratio: f64, c6: bool) -> f64 {
    let (flat, bonus, elevation) = if c6 { (8., 0.4, 1.25) } else { (4., 0., 1.) };
    let body =
        em * ratio * (1. + (em * 0.000175).min(0.14)) * (1. + 6. * em / (2000. + em) + bonus);
    (body + flat * em) * 1.075 * elevation * (1. + 0.461 * 0.7)
}

#[test]
fn moonbloom_consumes_prayer_once_and_elevates_body_and_flat_together() {
    for (case, ratio, c6) in [(6, 2.736, false), (7, 2.736, true), (8, 1.85, true)] {
        for build in 0..2 {
            let (input, row, items) = sample(case, build);
            let em = 315. + 187. * build as f64;
            let expected = bloom(em, ratio, c6);
            let h = hit(&input, &row);
            near(&h["panel"]["elemental_mastery"], em);
            near(&h["direct_moonbloom"]["expectation"], expected);
            near(&h["detail"]["flat"], em * if c6 { 8. } else { 4. });
            near(&h["detail"]["elevation"], if c6 { 0.25 } else { 0. });
            expect_preview(&input, &row, expected);
            let gain = request(
                json!({"operation":"gain","input":input,"source":row["source"],
                "stat":"ElementalMastery","step":23.,"count":1}),
            );
            near(
                &gain["points"][0]["delta"],
                bloom(em + 23., ratio, c6) - expected,
            );
            if build == 0 {
                let search = request(json!({"operation":"search","input":input,"inventory":items,
                    "source":row["stateSource"],"limit":2,"verify":true}));
                assert_eq!(search["rows"][0]["ids"][2], 6);
                near(&search["rows"][0]["value"], bloom(502., ratio, c6));
                near(&search["rows"][1]["value"], expected);
            }
        }
    }
}

fn beam(atk: f64, em_artifact: f64, crit: f64, ratio: f64) -> f64 {
    let mastery = em_artifact + (atk * 0.08).min(160.);
    atk * ratio
        * (1. + 6. * mastery / (2000. + mastery))
        * (1. + (atk * 0.00007).min(0.14))
        * 0.9
        * (1. + crit * 0.5)
}

#[test]
fn one_sandrone_declaration_can_read_two_branches_even_in_a_state() {
    let (mut input, conduct, inventory) = sample(9, 0);
    let (_, swirl, _) = sample(10, 0);
    input["artifacts"] = json!([]);
    for (case, ratio) in [(&conduct, 1.615), (&swirl, 2.4225)] {
        let value = beam(527.03, 0., 0.242, ratio);
        let h = hit(&input, case);
        near(&h["panel"]["elemental_mastery"], 42.1624);
        near(&h[case["reaction"].as_str().unwrap()]["expectation"], value);
        expect_preview(&input, case, value);
    }
    let source="state bare = {buffs: []}\ndmg ray = Sandrone.ChargedRayStellar @bare\nresult = ray.direct_stellarswirl.e + ray.direct_stellarconduct.e";
    let combined = 1.615 + 2.4225;
    let dsl = request(json!({"operation":"dsl","input":input,"source":source}));
    near(&dsl["result"], beam(527.03, 0., 0.242, combined));
    let gain = request(
        json!({"operation":"gain","input":input,"source":source,"stat":"ATKFixed","step":100.,"count":1}),
    );
    near(
        &gain["points"][0]["delta"],
        beam(627.03, 0., 0.242, combined) - beam(527.03, 0., 0.242, combined),
    );
    let search = request(
        json!({"operation":"search","input":input,"source":source,"inventory":inventory,"limit":2,"verify":true}),
    );
    assert_eq!(search["rows"].as_array().unwrap().len(), 2);
    for row in search["rows"].as_array().unwrap() {
        // Both builds keep Gladiator's two-piece ATK. Its four-piece normal
        // bonus and the Cryo goblet do not enter either direct stellar hit.
        let (atk, em) = if row["ids"][2] == 3 {
            (527.03 * 1.646 + 311., 0.)
        } else {
            (527.03 * 1.18 + 311., 187.)
        };
        near(&row["value"], beam(atk, em, 0.553, combined));
    }
}

#[test]
fn sandrone_five_pairs_keep_their_own_level_constellation_and_tactics() {
    let (mut input, mut row, _) = sample(9, 0);
    input["artifacts"] = json!([]);
    input["character"]["constellation"] = json!(6);
    input["character"]["skill1"] = json!(0);
    input["character"]["skill2"] = json!(14);
    input["character"]["skill3"] = json!(9);
    input["enemy"] = json!({"cryo_res":0.3,"anemo_res":0.8});
    row["skill"]["config"]["Sandrone"] = json!({"c2_ray_stacks":3,"prism_overcharge":true,
        "burst_tactics_stacks":7,"stellarconduct_hits":12});
    for (name, conduct, swirl, cryo_ratio, wind_ratio) in [
        ("ChargedRayStellar", 5, 18, 0.817, 1.2255),
        ("SkillPrismStellar", 11, 19, 0.513 * 4., 0.7695 * 4.),
        ("BurstBeamStellar", 14, 20, 3.9696 * 1.7, 5.9544 * 1.7),
        ("C4Resonator", 15, 21, 1.25, 1.875),
        ("C6ClusterStellar", 17, 22, 0.8, 1.2),
    ] {
        let cd = if conduct == 5 { 1.5 } else { 0.5 };
        let factor = 527.03 * 1.0368921 * (1.3 + 6. * 42.1624 / 2042.1624) * 1.2 * 0.7;
        for (idx, branch, ratio) in [
            (conduct, "direct_stellarconduct", cryo_ratio),
            (swirl, "direct_stellarswirl", wind_ratio),
        ] {
            row["skill"]["index"] = json!(idx);
            row["reaction"] = json!(branch);
            let h = hit(&input, &row);
            assert_eq!(h["skill"], name);
            near(&h["detail"]["ratio"], ratio);
            near(&h[branch]["non_critical"], factor * ratio);
            near(&h[branch]["critical"], factor * ratio * (1. + cd));
            near(
                &h[branch]["expectation"],
                factor * ratio * (1. + 0.242 * cd),
            );
        }
    }
}

#[test]
fn mizuki_direct_swirl_excludes_c1_reaction_flat_and_recalculates_only_convertible_mastery() {
    let (mut input, mut row, _) = sample(2, 0);
    input["artifacts"] = json!([]);
    input["buffs"] = json!([
        {"name":"ElementalMastery","config":{"ElementalMastery":{"value":635}}},
        {"name":"NahidaTalent1","config":{"NahidaTalent1":{"max_em":1000}}}
    ]);
    row["reaction"] = json!("direct_stellarswirl");
    for (idx, token, ratio) in [(14, "TalentStellarSwirl", 10.), (15, "C1StellarSwirl", 4.)] {
        row["skill"]["index"] = json!(idx);
        let source = format!("dmg h = YumemizukiMizuki.{token}\nresult = h.direct_stellarswirl.e");
        for active in [true, false] {
            input["character"]["params"]["YumemizukiMizuki"]["c1_reaction_active"] = json!(active);
            for (enhanced, em, crit, cd, res) in [
                (true, 1075., 0.25, 1.1, 1.05),
                (false, 1000., 0.15, 0.7, 0.9),
            ] {
                input["character"]["params"]["YumemizukiMizuki"]["enhanced_state"] =
                    json!(enhanced);
                let expected = ratio
                    * em
                    * (1. + 6. * em / (2000. + em) + 0.00045 * em)
                    * res
                    * (1. + crit * cd);
                let h = hit(&input, &row);
                near(&h["direct_stellarswirl"]["expectation"], expected);
                near(&h["detail"]["flat"], 0.);
                near(&h["panel"]["critical"], crit - 0.1);
                near(&h["panel"]["critical_damage"], cd - 0.2);
                near(
                    &request(json!({"operation":"dsl","input":input,"source":source}))["result"],
                    expected,
                );
            }
        }
    }
}

#[test]
fn ordinary_skills_share_the_defense_and_reaction_path_without_stellar_bonus() {
    for (case, index, branch, non_crit) in [
        (0, 7, "normal", 363. * 2.4005 * 0.5 * 0.9),
        (1, 16, "normal", (400. * 0.8084 + 126.5 * 10.) * 0.5 * 0.9),
        (2, 9, "normal", 126.5 * 10. * 0.5 * 1.05),
        (6, 7, "normal", 440. * 2.1888 * 1.126 * 0.5 * 1.075),
        (9, 4, "normal", 527.03 * 2.4225 * 0.5 * 0.9),
        (
            9,
            4,
            "melt",
            527.03 * 2.4225 * 0.5 * 0.9 * 1.5 * (1. + 25. * 42.1624 / (9. * 1442.1624)),
        ),
    ] {
        let (mut input, mut row, _) = sample(case, 0);
        input["artifacts"] = json!([]);
        row["skill"]["index"] = json!(index);
        row["reaction"] = json!(branch);
        near(&hit(&input, &row)[branch]["non_critical"], non_crit);
    }
}

#[test]
fn custom_buffs_keep_reaction_bonus_and_final_multiplier_separate_across_single_entries() {
    let (mut input, row, inventory) = sample(3, 0);
    input["buffs"] = json!([
        {"name":"DefPenetration","config":{"DefPenetration":{"p":60}}},
        {"name":"DEFMinus","config":{"DEFMinus":{"p":20}}},
        {"name":"EnhanceOrdinaryReaction","config":{"EnhanceOrdinaryReaction":{"p":25}}},
        {"name":"IndependentDamageMultiplier","config":{"IndependentDamageMultiplier":{"p":0}}},
        {"name":"BaseDmg","config":{"BaseDmg":{"value":1320}}},
        {"name":"FinalDamageMultiplier","config":{"FinalDamageMultiplier":{"p":150}}}
    ]);
    // Equal levels, remaining DEF 0.8 × 0.4, 0 EM. Only the flat term survives.
    let h = hit(&input, &row);
    near(&h["vaporize"]["non_critical"], 3375.);
    let source = row["source"].as_str().unwrap().replace(".e ", ".n ");
    near(&request(json!({"operation":"dsl","input":input,"source":source}))["result"], 3375.);
    let gain = request(json!({"operation":"gain","input":input,"source":source,
        "stat":"ElementalMastery","step":100.,"count":1}));
    near(&gain["points"][0]["delta"], 500.);
    let best = request(json!({"operation":"search","input":input,"inventory":inventory,
        "source":source,"limit":2,"verify":true}));
    assert_eq!(best["rows"][0]["ids"][2], 6);
    near(&best["rows"][0]["value"], 3375. + 7500. * 187. / 1587.);
    let reactions = request(json!({"operation":"transformative","input":input}));
    near(&reactions["bloom"], 1446.8535 * 2. * 1.25 * 0.9 * 1.5);
    near(&reactions["crystallize"], 1851.060302734375);
}

#[test]
fn custom_buffs_separate_lunar_and_stellar_flats_from_body_and_final_damage() {
    let buffs = json!([
        {"name":"StellarConductDamageMultiplier","config":{"StellarConductDamageMultiplier":{"p":0}}},
        {"name":"MoonReactionDamageMultiplier","config":{"MoonReactionDamageMultiplier":{"p":0}}},
        {"name":"ExtraDmgMoonReaction","config":{"ExtraDmgMoonReaction":{"value":400}}},
        {"name":"ExtraDmgStellarReaction","config":{"ExtraDmgStellarReaction":{"value":200}}},
        {"name":"EnhanceOrdinaryReaction","config":{"EnhanceOrdinaryReaction":{"p":25}}},
        {"name":"ElevateStellarGlimmerReaction","config":{"ElevateStellarGlimmerReaction":{"p":20}}},
        {"name":"FinalDamageMultiplier","config":{"FinalDamageMultiplier":{"p":150}}}
    ]);
    let (mut input, conduct, _) = sample(9, 0);
    let (_, swirl, _) = sample(10, 0);
    input["artifacts"] = json!([]);
    input["buffs"] = buffs.clone();
    near(&hit(&input, &conduct)["direct_stellarconduct"]["non_critical"], 324.);
    near(&hit(&input, &swirl)["direct_stellarswirl"]["non_critical"],
        (beam(527.03, 0., 0., 2.4225) + 180.) * 1.8);
    let (mut input, bloom, _) = sample(6, 0);
    input["buffs"] = buffs.clone();
    near(&hit(&input, &bloom)["direct_moonbloom"]["non_critical"], (1260. + 400.) * 1.075 * 1.5);
    let (mut input, heal, _) = sample(0, 0);
    input["buffs"] = buffs;
    input["buffs"].as_array_mut().unwrap().extend([
        json!({"name":"HealingBonus","config":{"HealingBonus":{"p":35}}}),
        json!({"name":"IncomingHealingBonus","config":{"IncomingHealingBonus":{"p":15}}}),
    ]);
    let result = hit(&input, &heal);
    near(&result["panel"]["healing_bonus"], 0.35);
    near(&result["normal"]["expectation"], (96. * 0.3629 + 105.93) * 1.5);
}

#[test]
fn zero_lunar_body_preserves_the_prayer_while_other_multiplier_scopes_are_isolated() {
    let (mut input, mut row, _) = sample(7, 0);
    input["character"]["skill3"] = json!(12);
    row["skill"]["config"]["Lauma"]["grass_count"] = json!(3);
    input["buffs"] = json!([{"name":"MoonReactionDamageMultiplier","config":{"MoonReactionDamageMultiplier":{"p":0}}}]);
    near(
        &hit(&input, &row)["direct_moonbloom"]["non_critical"],
        315. * 8.723 * 1.075 * 1.25,
    );
    input["character"]["params"]["Lauma"]["pale_hymn_active"] = json!(false);
    near(&hit(&input, &row)["direct_moonbloom"]["non_critical"], 0.);
    input["buffs"] = json!([]);
    near(
        &hit(&input, &row)["direct_moonbloom"]["non_critical"],
        315. * 2.736 * 3. * 1.055125 * (1.4 + 6. * 315. / 2315.) * 1.075 * 1.25,
    );

    let (mut input, conduct, _) = sample(9, 0);
    let (_, swirl, _) = sample(10, 0);
    input["artifacts"] = json!([]);
    input["buffs"] = json!([
        {"name":"IndependentDamageMultiplier","config":{"IndependentDamageMultiplier":{"p":0}}},
        {"name":"StellarSwirlDamageMultiplier","config":{"StellarSwirlDamageMultiplier":{"p":150}}},
        {"name":"StellarConductBaseMultiplier","config":{"StellarConductBaseMultiplier":{"value":0.7}}}
    ]);
    near(
        &hit(&input, &conduct)["direct_stellarconduct"]["expectation"],
        beam(527.03, 0., 0.242, 1.615) * 1.7,
    );
    near(
        &hit(&input, &swirl)["direct_stellarswirl"]["expectation"],
        beam(527.03, 0., 0.242, 2.4225) * 1.5,
    );
}

fn naked(name: &str, weapon: &str, co: u8, params: Value) -> Value {
    json!({
        "character":{"name":name,"level":90,"ascend":false,"constellation":co,
            "skill1":9,"skill2":9,"skill3":9,"params":{(name):params}},
        "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "buffs":[],"artifacts":[],"enemy":null,"artifact_config":null
    })
}

fn attack(input: &Value, index: usize, branch: &str, config: Value) -> Value {
    request(
        json!({"operation":"hit","input":input,"skill":{"index":index,"config":config},"branch":branch}),
    )
}

#[test]
fn odette_splendor_changes_crit_independent_body_and_self_elevation() {
    for (co, stacks, atk, res, elevation) in
        [(0, 4., 519.85, 0.9, 1.), (6, 6., 738.187, 1.05, 1.45)]
    {
        let input = naked(
            "Odette",
            "DullBlade",
            co,
            json!({
                "radiance_mode":2,"marvelous_splendor_stacks":6,"snow_swan_dream":true,"solo_dance_double":true
            }),
        );
        for (i, branch, ratio, base) in [
            (12, "direct_stellarconduct", 5.5037, 0.),
            (13, "direct_stellarswirl", 8.2555, atk * 0.00007),
        ] {
            let h = attack(&input, i, branch, json!("NoConfig"));
            near(&h["panel"]["atk"], atk);
            near(
                &h[branch]["expectation"],
                atk * ratio
                    * (1. + base)
                    * (1.5 + 0.15 * stacks)
                    * res
                    * elevation
                    * (1. + 0.05 * 0.884),
            );
        }
        near(
            &attack(&input, 10, "normal", json!("NoConfig"))["normal"]["non_critical"],
            atk * 1.9454 * 0.5 * res,
        );
        let mut equipped = input.clone();
        for (fixed, multiplier) in [(2000. - atk, 1.15), (4000. - atk, 1.30)] {
            equipped["buffs"] = json!([
                {"name":"ATKFixed","config":{"ATKFixed":{"value":fixed}}},
                {"name":"StellarSwirlDamageMultiplier","config":{"StellarSwirlDamageMultiplier":{"p":150}}}
            ]);
            let h = attack(&equipped, 13, "direct_stellarswirl", json!("NoConfig"));
            near(&h["detail"]["multiplier"], multiplier * 1.5);
            near(
                &h["direct_stellarswirl"]["non_critical"],
                (atk + fixed)
                    * 8.2555
                    * 1.14
                    * (1.5 + 0.15 * stacks)
                    * res
                    * elevation
                    * multiplier
                    * 1.5,
            );
        }
    }
}

#[test]
fn ice_condensation_reads_the_travelers_own_ratio_and_keeps_its_base_addition_after_k() {
    for (role, ratio) in [("AetherCryo", 1.2002), ("LumineCryo", 1.428)] {
        let atk = 492.28;
        let em = atk * 0.08 + 120.;
        let mut input = naked(
            role,
            "DullBlade",
            2,
            json!({"cold_glow_stacks":8,"radiance_mode":1,"c2_em_state":2}),
        );
        let config = json!({(role):{"e_infusion":true}});
        for (mode, branch) in [(1, "direct_stellarconduct"), (2, "direct_stellarswirl")] {
            input["character"]["params"][role]["radiance_mode"] = json!(mode);
            for m in [0., 1., 2.] {
                input["buffs"] = if mode == 1 {
                    json!([{"name":"StellarConductBaseMultiplier","config":{"StellarConductBaseMultiplier":{"value":m-1.}}}])
                } else {
                    json!([{"name":"StellarSwirlDamageMultiplier","config":{"StellarSwirlDamageMultiplier":{"p":m*100.}}}])
                };
                let h = attack(&input, 16, branch, config.clone());
                let body = if mode == 1 {
                    ratio * m + 1.4
                } else {
                    (ratio + 1.4) * m
                };
                let expected =
                    atk * body * (1. + 0.000035 * atk) * (1. + 6. * em / (2000. + em)) * 0.9;
                near(&h[branch]["non_critical"], expected);
                near(&h["panel"]["elemental_mastery"], em);
                near(&h["detail"]["base_addend"], 1.4 * atk);
                let source=format!("dmg c = {role}.ChargedIceCondensation2({{e_infusion:true}})\nresult = c.{branch}.n");
                near(
                    &request(json!({"operation":"dsl","input":input,"source":source}))["result"],
                    expected,
                );
            }
        }
        input["buffs"] = json!([]);
        input["character"]["params"][role]["radiance_mode"] = json!(0);
        near(
            &attack(&input, 16, "normal", config)["normal"]["non_critical"],
            atk * (ratio + 1.4) * 0.45,
        );
    }
}

#[test]
fn qiqi_healing_uses_attack_and_keeps_its_owner_bonus() {
    let mut input = naked(
        "Qiqi",
        "DullBlade",
        0,
        json!({"stellar_conduct_state":true}),
    );
    for (index, ratio, fixed) in [(13, 0.1901, 148.), (14, 1.2528, 991.), (18, 1.62, 1270.)] {
        let h = attack(&input, index, "normal", json!("NoConfig"));
        near(&h["normal"]["expectation"], (472. * ratio + fixed) * 1.222);
        assert_eq!(h["kind"], "heal");
    }
    for (co, radiance, atk) in [
        (1, true, 472.),
        (2, false, 472.),
        (2, true, 708.),
        (6, true, 708.),
    ] {
        input["character"]["constellation"] = json!(co);
        input["character"]["params"]["Qiqi"]["stellar_conduct_state"] = json!(radiance);
        let q = attack(&input, 19, "direct_stellarconduct", json!("NoConfig"));
        near(&q["panel"]["atk"], atk);
        near(
            &q["direct_stellarconduct"]["expectation"],
            atk * 5.352 * 0.9 * 1.025,
        );
        let e = attack(&input, 13, "normal", json!("NoConfig"));
        near(&e["normal"]["expectation"], (0.1901 * atk + 148.) * 1.222);
    }
    let source="dmg q = Qiqi.QStellar\ndmg heal = Qiqi.EHeal1\nresult = q.direct_stellarconduct.e + heal.normal.e";
    near(
        &request(json!({"operation":"dsl","input":input,"source":source}))["result"],
        708. * 5.352 * 0.9 * 1.025 + (0.1901 * 708. + 148.) * 1.222,
    );
}

#[test]
fn yae_separates_sakura_defense_ignore_burst_toggle_and_stellar_critical_damage() {
    let input = naked(
        "YaeMiko",
        "ApprenticesNotes",
        6,
        json!({"sakura_level":4,"stellar_conduct_state":true}),
    );
    let config = json!({"YaeMiko":{"c4_q_buff":true}});
    let e = attack(&input, 7, "normal", config.clone());
    near(
        &e["normal"]["non_critical"],
        525. * 1.0921 * 1.3 * 0.9 / 1.4,
    );
    let q = attack(&input, 11, "normal", config.clone());
    near(&q["normal"]["non_critical"], 525. * 4.68 * 2. * 0.9 / 2.);
    for (idx, ratio) in [(14, 0.5), (16, 2.)] {
        let h = attack(&input, idx, "direct_stellarconduct", config.clone());
        near(
            &h["direct_stellarconduct"]["expectation"],
            525. * ratio * (1. + 1200. / 2200.) * 0.9 * (1. + 0.242 * 2.5),
        );
    }
    let source="dmg turret = YaeMiko.E1\ndmg burst = YaeMiko.Q1({c4_q_buff:true})\nresult = turret.normal.n + burst.normal.n";
    let result = request(json!({"operation":"dsl","input":input,"source":source}));
    near(
        &result["result"],
        525. * 1.0921 * 1.3 * 0.9 / 1.4 + 525. * 4.68 * 0.9,
    );
}

#[test]
fn mitya_uses_live_beacons_mode_and_field_for_em_based_stellar_skills() {
    let mut input = naked(
        "Mitya",
        "ApprenticesNotes",
        6,
        json!({
            "core_mode":1,"beacons":5,"crit_stacks":4,"on_field":false,"polestar":true,"field_hits":2
        }),
    );
    let em = 100. + 5. * 30. + 123.;
    let body = em * 1.5 * (1. + em * 0.00028) * (1. + 6. * em / (2000. + em)) * 1.2 * 1.05;
    for (index, ratio) in [(12, 1.44), (13, 1.656 * 5.), (15, 3.)] {
        let h = attack(&input, index, "direct_stellarconduct", json!("NoConfig"));
        near(&h["panel"]["elemental_mastery"], em);
        near(
            &h["direct_stellarconduct"]["expectation"],
            body * ratio * 1.15 * (1. + 0.25 * 0.884),
        );
    }
    near(
        &attack(&input, 11, "normal", json!("NoConfig"))["normal"]["non_critical"],
        448. * 1.296 * 1.15 * 1.3 * 1.05 * 0.5,
    );
    input["character"]["params"]["Mitya"]["core_mode"] = json!(2);
    input["character"]["params"]["Mitya"]["on_field"] = json!(true);
    let em = 334.;
    let h = attack(&input, 8, "direct_stellarconduct", json!("NoConfig"));
    near(
        &h["direct_stellarconduct"]["expectation"],
        em * 4.032
            * 1.5
            * (1. + em * 0.00028)
            * (1. + 6. * em / (2000. + em))
            * 1.2
            * 1.05
            * (1. + 0.25 * 1.284),
    );
    near(
        &attack(&input, 14, "normal", json!("NoConfig"))["normal"]["non_critical"],
        (448. * 6.0048 + em * 12.0096) * 1.3 * 1.05 * 0.5,
    );
}

#[test]
fn alyosha_precision_changes_attack_before_healing_and_recharge_only_boosts_electro() {
    for (co, stacks, em) in [(0, 1., 0.), (6, 2., 100.)] {
        let input = naked(
            "Alyosha",
            "BeginnersProtector",
            co,
            json!({
                "hunter_precision_stacks":2,"stellar_conduct_state":true
            }),
        );
        let atk = 450.5 * (1. + stacks * 0.212);
        let h = attack(&input, 9, "normal", json!("NoConfig"));
        near(&h["panel"]["atk"], atk);
        near(&h["panel"]["elemental_mastery"], em);
        near(
            &h["normal"]["non_critical"],
            atk * 5.161 * (1. + 1.267 * 0.35) * 0.45,
        );
        near(
            &attack(&input, 13, "normal", json!("NoConfig"))["normal"]["expectation"],
            atk * 1.2,
        );
        if co >= 4 {
            near(
                &attack(&input, 14, "normal", json!("NoConfig"))["normal"]["expectation"],
                atk * 0.6,
            );
        }
    }
}

#[test]
fn valeriy_shield_scaling_and_directive_use_separate_resources() {
    let mut input = naked(
        "Valeriy",
        "DullBlade",
        6,
        json!({
            "radiance":false,"directive":true,"momentum":100,"shield_overflow":5,
            "c2_active":true,"c6_active":true,"on_field":true
        }),
    );
    input["buffs"] = json!([{"name":"ShieldStrength","config":{"ShieldStrength":{"p":20}}}]);
    let shield = attack(&input, 9, "normal", json!("NoConfig"));
    assert_eq!(shield["kind"], "shield");
    near(
        &shield["normal"]["expectation"],
        ((3.760128 + 0.08 * 5.) * 545.6 + 2881.4229) * 1.2,
    );
    near(&shield["normal"]["critical"], 0.);
    let e = attack(&input, 8, "normal", json!("NoConfig"));
    near(&e["panel"]["elemental_mastery"], 100.);
    near(
        &e["normal"]["expectation"],
        545.6 * (2.988 + 0.43776 + 0.3) * 0.45 * 1.075,
    );
    input["character"]["params"]["Valeriy"]["radiance"] = json!(true);
    let r = attack(&input, 4, "normal", json!("NoConfig"));
    near(&r["normal"]["non_critical"], 545.6 * 4.1256 * 2. * 0.45);
}

#[test]
fn vesna_uses_final_attack_for_stellar_base_and_scales_manual_coverage() {
    let mut input = naked(
        "Vesna",
        "DullBlade",
        0,
        json!({"stance":true,"radiance":true,"disciplinary_stacks":0,"anemo_cryo_count":1,"other_count":1}),
    );
    input["buffs"] = json!([
        {"name":"MakhairaAquamarine","config":{"MakhairaAquamarine":{"refine":5,"em":900}}},
        {"name":"ThrillingTalesOfDragonSlayers","config":{"ThrillingTalesOfDragonSlayers":{"refine":3,"ratio":0.5}}},
        {"name":"VodyanitsaC6","config":{"VodyanitsaC6":{"constellation":6}}}
    ]);
    let h = attack(&input, 13, "direct_stellarswirl", json!("NoConfig"));
    let atk = 539. * (1. + 0.06 + 0.18) + 900. * 0.48 * 0.3;
    near(&h["panel"]["atk"], atk);
    near(&h["panel"]["bonus_cryo"], 0.6);
    near(&h["panel"]["bonus_hydro"], 0.6);
    near(&h["detail"]["base_bonus"], atk * 0.00007);
    near(&h["detail"]["elevation"], 0.25);
}

#[test]
fn vesna_spirit_discipline_and_body_remain_distinct_in_both_modes() {
    let mut input = naked(
        "Vesna",
        "DullBlade",
        6,
        json!({
            "stance":true,"radiance":true,"disciplinary_stacks":0,"anemo_cryo_count":1,"other_count":1
        }),
    );
    let atk = 539. * (1. + 0.4 + 0.18);
    let expected = atk * (1. + atk * 0.00007) * (1.2 + 450. / 2075.) * 1.2 * 0.9;
    for (index, base) in [
        (13, 2.016),
        (14, 0.8064),
        (15, 2.8224),
        (17, 4.7376),
        (19, 2.),
    ] {
        let h = attack(&input, index, "direct_stellarswirl", json!("NoConfig"));
        near(
            &h["direct_stellarswirl"]["non_critical"],
            expected * base * 1.6,
        );
    }
    let source="dmg body = Vesna.C6Body\ndmg spirit = Vesna.C6Spirit\nresult = body.normal.n + spirit.direct_stellarswirl.n";
    near(
        &request(json!({"operation":"dsl","input":input,"source":source}))["result"],
        atk * 1.5 * 0.45 + expected * 3.2,
    );
    input["character"]["params"]["Vesna"]["radiance"] = json!(false);
    near(
        &attack(&input, 13, "normal", json!("NoConfig"))["normal"]["non_critical"],
        539. * 1.4 * 2.016 * 1.6 * 0.45,
    );
}

#[test]
fn anastasya_honors_use_each_original_element() {
    for (co, crit, atk, em) in [
        (0, 0.48, 0., 0.),
        (1, 0.48, 0.30, 120.),
        (4, 0.624, 0.39, 156.),
    ] {
        let input = naked("Anastasya", "HuntersBow", co, json!({
            "protection":2, "radiance":1, "cryo_honors":2, "non_cryo_honors":2, "burst_active":true
        }));
        let result = request(json!({"operation":"panel","input":input}));
        near(&result["critical_damage"], 0.884 + crit);
        near(&result["atk"], 541. * (1. + atk));
        near(&result["elemental_mastery"], em);
    }
}

#[test]
fn anastasya_honors_keep_fractional_shares_and_glory_changes_both_lance_branches() {
    let mut input = naked(
        "Anastasya",
        "HuntersBow",
        6,
        json!({
            "protection":2,"radiance":1,"honors":3.5,"burst_active":true
        }),
    );
    let atk = 541. * (1. + 3.5 * 1.3 * 0.15);
    let crit = 0.884 + 3.5 * 1.3 * 0.12;
    let body = atk * 1.3 * (1. + atk * 0.00007) * 1.25 * 0.9;
    for (radiance, branch, ratio, coefficient, final_ratio) in [
        (1, "direct_stellarconduct", 0.780051, 1., 2.8056),
        (2, "direct_stellarswirl", 1.170076, 1.1, 4.2084),
    ] {
        input["character"]["params"]["Anastasya"]["radiance"] = json!(radiance);
        let h = attack(&input, 19, branch, json!("NoConfig"));
        near(&h["panel"]["atk"], atk);
        near(&h["detail"]["coefficient"], coefficient);
        near(
            &h[branch]["critical"],
            body * ratio * coefficient * (1. + crit),
        );
        near(
            &attack(&input, 33, branch, json!("NoConfig"))[branch]["non_critical"],
            body * final_ratio * coefficient * 2.5,
        );
    }
    input["character"]["params"]["Anastasya"]["radiance"] = json!(0);
    near(
        &attack(&input, 19, "normal", json!("NoConfig"))["normal"]["non_critical"],
        atk * 1.128571 * 1.3 * 0.45,
    );
}

#[test]
fn mercy_bonus_is_a_reaction_bonus_with_separate_cryogenic_critical_damage() {
    let input = naked(
        "Anastasya",
        "HuntersBow",
        6,
        json!({
            "protection":1,"radiance":2,"honors":0,"burst_active":true
        }),
    );
    let source="dmg crown = Anastasya.CrownFinal\ndmg encore = Anastasya.EncoreReturn\nresult = crown.direct_stellarswirl.c + encore.direct_stellarswirl.c";
    let expected = 541.
        * (0.9072 + 2. * 6.012)
        * 1.1
        * (1. + 541. * 0.00007)
        * 1.3
        * 1.15
        * 0.9
        * (1. + 0.884 + 0.5);
    near(
        &request(json!({"operation":"dsl","input":input,"source":source}))["result"],
        expected,
    );
}

#[test]
fn danica_order_scales_the_body_before_ode_flat_and_does_not_scale_burst_crit() {
    let mut input = naked(
        "Danica",
        "WasterGreatsword",
        6,
        json!({
            "form":2,"radiance":true,"ode":0,"burst_active":true,"cleaning_stacks":3,"order":true
        }),
    );
    let atk = 522. * 1.288;
    let branch = "direct_stellarconduct";
    for (ode, flat) in [(0, 0.), (1, 0.8), (2, 5.), (10, 5.)] {
        input["character"]["params"]["Danica"]["ode"] = json!(ode);
        let ordered = attack(&input, 23, branch, json!("NoConfig"));
        let body = atk * 1.436544 * (1. + atk * 0.00007) * (1. + 0.70272 * 2.2) * 1.5;
        let critical = (0.05 + 0.1 * atk / 2000.) * (0.5 + atk / 2000.);
        near(&ordered["detail"]["flat"], atk * flat);
        near(
            &ordered[branch]["expectation"],
            (body + atk * flat) * 1.15 * 1.1 * (1. + critical),
        );
        let q = attack(&input, 19, branch, json!("NoConfig"));
        near(
            &q[branch]["expectation"],
            (atk * 0.795888 * (1. + atk * 0.00007) + atk * flat) * 1.15 * 1.1 * 1.025,
        );
    }
}

#[test]
fn danica_guard_converts_attack_before_the_shield_and_ode() {
    let mut input = naked(
        "Danica",
        "WasterGreatsword",
        6,
        json!({
            "form":1,"radiance":true,"ode":3,"burst_active":true,"cleaning_stacks":0,"order":false
        }),
    );
    for (radiance, guard_ratio, res_mult) in [(true, 0.2, 1.1), (false, 0., 1.025)] {
        input["character"]["params"]["Danica"]["radiance"] = json!(radiance);
        let atk = 522. * (1. + 0.288 + 0.2) * (1. + guard_ratio);
        let shield = attack(&input, 13, "normal", json!("NoConfig"));
        near(&shield["normal"]["expectation"], atk * 4.202496 + 3220.4138);
        let h = attack(&input, 10, "direct_stellarconduct", json!("NoConfig"));
        near(
            &h["direct_stellarconduct"]["non_critical"],
            (atk * 1.22112 * (1. + atk * 0.00007) + 0.8 * atk) * 1.15 * res_mult,
        );
    }
}

#[test]
fn cyno_keeps_the_extra_mastery_inside_the_stellar_body_and_outside_ordinary_scaling() {
    let mut input = naked(
        "Cyno",
        "BeginnersProtector",
        2,
        json!({
            "after_q":true,"stellar_conduct_state":true,"c2_stack":4
        }),
    );
    let config = json!({"Cyno":{"under_judication":true}});
    let em = 100. + 200.;
    let e = attack(&input, 9, "normal", config.clone());
    near(
        &e["normal"]["non_critical"],
        503. * 2.8224 * (1. + 0.4 + 0.35) * 0.45,
    );
    let bolt = attack(&input, 10, "normal", config.clone());
    near(
        &bolt["normal"]["non_critical"],
        (503. + 2.5 * em) * 1.4 * 0.45,
    );
    let stellar_body = 503. * 2. + 6. * em;
    let mastery_bonus = 6. * em / (2000. + em);
    // A legacy preset inherits four stacks only when the separate counter is absent.
    let star = attack(&input, 11, "direct_stellarconduct", config.clone());
    near(
        &star["direct_stellarconduct"]["non_critical"],
        stellar_body * (1. + mastery_bonus + 4. * 0.16) * 0.9,
    );
    input["character"]["params"]["Cyno"]["c2_stellar_stack"] = json!(0);
    let no_stacks = attack(&input, 11, "direct_stellarconduct", config.clone());
    near(
        &no_stacks["direct_stellarconduct"]["non_critical"],
        stellar_body * (1. + mastery_bonus) * 0.9,
    );
    let normal = attack(&input, 12, "normal", config);
    near(
        &normal["normal"]["non_critical"],
        (503. * 1.5475 + 1.5 * em) * 1.4 * 0.45,
    );
}

#[test]
fn wriothesley_c6_critical_applies_to_the_original_punch_and_not_the_extra_cone() {
    let mut input = naked(
        "Wriothesley",
        "ApprenticesNotes",
        6,
        json!({
            "talent2_stack":4,"stellar_conduct_state":true
        }),
    );
    let config = json!({"Wriothesley":{"under_chilling_penalty":true}});
    let atk = 496. * (1. + 0.06 * 4.);
    let branch = "direct_stellarconduct";
    for (index, ratio, crit) in [
        (12, 0.53152 * 1.7031, 0.15 * 1.684),
        (15, 2.7533, 0.15 * 1.684),
        (17, 0.55066, 0.05 * 0.884),
    ] {
        near(
            &attack(&input, index, branch, config.clone())[branch]["expectation"],
            atk * ratio * 1.3 * 0.9 * (1. + crit),
        );
    }
    near(
        &attack(&input, 10, "normal", config.clone())["normal"]["non_critical"],
        atk * 2.2896 * 2.6 * 0.45,
    );
    input["character"]["params"]["Wriothesley"]["talent2_stack"] = json!(5);
    input["buffs"] = json!([{"name":"IndependentDamageMultiplier","config":{"IndependentDamageMultiplier":{"p":165}}}]);
    let atk = 496. * 1.3;
    let normal = atk * 1.79642988 * 1.65 * 0.45;
    near(
        &attack(&input, 0, "normal", config.clone())["normal"]["non_critical"],
        normal,
    );
    near(
        &attack(&input, 15, branch, config.clone())[branch]["non_critical"],
        atk * 2.7533 * 1.5 * 1.3 * 0.9,
    );
    near(
        &attack(&input, 17, branch, config.clone())[branch]["non_critical"],
        atk * 0.55066 * 1.3 * 0.9,
    );
    input["character"]["params"]["Wriothesley"]["stellar_conduct_state"] = json!(false);
    near(
        &attack(&input, 0, "normal", config)["normal"]["non_critical"],
        normal * 1.25,
    );
}

#[test]
fn lunar_teammate_constellations_apply_once_and_keep_personal_scaling() {
    let branch = "direct_moonelectro";
    let damage = |input: &Value, index| {
        attack(input, index, branch, json!("NoConfig"))[branch]["non_critical"].clone()
    };
    let check_target = |input: &Value, skill: &str, expected: f64| {
        let source = format!("dmg hit = {skill}\nresult = hit.direct_moonelectro.n");
        let preview = request(json!({"operation":"dsl","input":input,"source":source}));
        near(&preview["result"], expected);
        let search = request(json!({"operation":"search","input":input,"source":source,
            "inventory":[],"allow_partial":true,"limit":1,"verify":true}));
        near(&search["rows"][0]["value"], expected);
        let gain = request(json!({"operation":"gain","input":input,"source":source,
            "stat":"ElementalMastery","step":23.,"count":1}));
        near(&gain["base"], expected);
    };
    let mut ineffa = naked(
        "Ineffa",
        "BeginnersProtector",
        1,
        json!({"em_bonus_active":false,"moonelectro_relay_active":false}),
    );
    // 515 ATK gives her own 12.875%. Flins turns 10% RES into -15%.
    let body = 515. * 0.65 * 3. * 1.12875;
    let shred = json!({"name":"FlinsC2","config":{"FlinsC2":{"full_moon":true}}});
    ineffa["buffs"] = json!([shred,shred,{"name":"IneffaC1","config":"NoConfig"}]);
    near(&damage(&ineffa, 11), body * 1.075);
    check_target(&ineffa, "Ineffa.TalentOverclocking", body * 1.075);
    ineffa["buffs"] = json!([{"name":"FlinsC2","config":{"FlinsC2":{"full_moon":false}}}]);
    near(&damage(&ineffa, 11), body * 0.9);

    let mut flins = naked(
        "Flins",
        "BeginnersProtector",
        2,
        json!({"talent1_active":false,"full_moon":true}),
    );
    let em = 537. * 0.08;
    let body = 537. * 2.1047 * 3. * 1.075;
    for (atk, bonus) in [(0, 0.), (1250, 0.3125), (2000, 0.5), (3500, 0.5)] {
        let grant = json!({"name":"IneffaC1","config":{"IneffaC1":{"atk":atk}}});
        flins["buffs"] = json!([shred,grant,grant]);
        let expected = body * (1.2 + bonus + 6. * em / (2000. + em));
        near(&damage(&flins, 18), expected);
        check_target(&flins, "Flins.BurstFinalMoonelectro", expected);
    }
    flins["buffs"] = json!([{"name":"IneffaC1","config":"NoConfig","lock":true}]);
    near(&damage(&flins, 18), body * (1.2 + 6. * em / (2000. + em)));
}

#[test]
fn direct_lunar_charged_uses_its_owners_attack_and_percent_caps() {
    let flins = naked(
        "Flins",
        "BeginnersProtector",
        2,
        json!({"talent1_active":true,"full_moon":true}),
    );
    let branch = "direct_moonelectro";
    let h = attack(&flins, 18, branch, json!("NoConfig"));
    let em = 537. * 0.08;
    near(&h["panel"]["elemental_mastery"], em);
    near(
        &h[branch]["non_critical"],
        537. * 2.1047 * 3. * (1. + 537. * 0.00007) * (1.2 + 6. * em / (2000. + em)) * 1.075,
    );
    let mut ineffa = naked(
        "Ineffa",
        "BeginnersProtector",
        2,
        json!({"em_bonus_active":true,"moonelectro_relay_active":true}),
    );
    for (amount, base, bonus) in [(0., 0.03605, 0.12875), (2500., 0.14, 0.5)] {
        ineffa["buffs"] = json!([{"name":"ATKFixed","config":{"ATKFixed":{"value":amount}}}]);
        let atk = 515. + amount;
        let em = atk * 0.06;
        let hit = attack(&ineffa, 11, branch, json!("NoConfig"));
        near(
            &hit[branch]["non_critical"],
            atk * 0.65 * 3. * (1. + base) * (1. + bonus + 6. * em / (2000. + em)) * 0.9,
        );
    }
}

#[test]
fn flins_c4_changes_base_attack_percentage_and_both_mastery_conversion_limits() {
    for (co, fixed, atk, em) in [
        (3, 0., 537., 42.96),
        (4, 0., 644.4, 64.44),
        (4, 100., 744.4, 74.44),
        (3, 2000., 2537., 160.),
        (4, 2000., 2644.4, 220.),
    ] {
        let mut input = naked(
            "Flins",
            "BeginnersProtector",
            co,
            json!({"talent1_active":true,"full_moon":false}),
        );
        input["buffs"] = json!([{"name":"ATKFixed","config":{"ATKFixed":{"value":fixed}}}]);
        let h = attack(&input, 18, "direct_moonelectro", json!("NoConfig"));
        near(&h["panel"]["base_atk"], 537.);
        near(&h["panel"]["atk"], atk);
        near(&h["panel"]["elemental_mastery"], em);
        let bonus = (atk * 0.00007_f64).min(0.14);
        near(
            &h["direct_moonelectro"]["non_critical"],
            atk * 2.1047 * 3. * (1. + bonus) * (1. + 6. * em / (2000. + em)) * 0.9,
        );
    }
}

#[test]
fn nefer_veil_is_independent_of_the_lunar_mastery_bonus_and_c1_enters_the_body() {
    let mut input = naked(
        "Nefer",
        "ApprenticesNotes",
        6,
        json!({
            "veil_stacks":5,"talent1_active":true,"full_moon":true,"c4_shadow_dance_active":true
        }),
    );
    for (stacks, em) in [(0., 100.), (2.5, 100.), (3., 200.), (4.5, 200.), (5., 300.)] {
        input["character"]["params"]["Nefer"]["veil_stacks"] = json!(stacks);
        let h = attack(&input, 11, "direct_moonbloom", json!("NoConfig"));
        near(&h["panel"]["elemental_mastery"], em);
        let body = em * (1.728 + 0.6) * (1. + 0.08 * stacks);
        near(
            &h["direct_moonbloom"]["non_critical"],
            body * (1. + em * 0.000175) * (1. + 6. * em / (2000. + em)) * 1.15 * 1.05,
        );
    }
}

#[test]
fn nefer_dendro_shred_requires_both_c4_and_an_active_shadow_dance() {
    for (co, active, resistance) in [
        (0, true, 0.9),
        (3, true, 0.9),
        (4, false, 0.9),
        (4, true, 1.05),
    ] {
        let input = naked(
            "Nefer",
            "ApprenticesNotes",
            co,
            json!({
                "veil_stacks":0,"talent1_active":false,"full_moon":false,
                "c4_shadow_dance_active":active
            }),
        );
        let normal = attack(&input, 8, "normal", json!("NoConfig"));
        near(
            &normal["normal"]["non_critical"],
            (529. * 1.3749 + 100. * 2.7498) * 0.5 * resistance,
        );
        let lunar = attack(&input, 11, "direct_moonbloom", json!("NoConfig"));
        let ratio = if co >= 1 { 2.328 } else { 1.728 };
        near(
            &lunar["direct_moonbloom"]["non_critical"],
            100. * ratio * (1. + 600. / 2100.) * resistance,
        );
    }
}
