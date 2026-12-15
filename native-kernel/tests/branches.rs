use mona_native::execute_json;
use serde_json::{json, Value};

// Reuse the synthetic inputs from issue 01. No old result or ranking is an oracle.
fn sample(case: usize, build: usize) -> (Value, Value, Value) {
    let snapshot: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/observations.json"
    )).unwrap();
    let bag: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/single.json"
    )).unwrap();
    let row = &snapshot["branches"][case];
    let mut input = json!({});
    for key in ["character", "weapon", "artifact_config", "enemy", "buffs"] {
        input[key] = row[key].clone();
    }
    input["artifacts"] = bag["builds"][build].as_array().unwrap().iter()
        .map(|id| bag["inventory"].as_array().unwrap().iter().find(|a| a["id"] == *id).unwrap().clone())
        .collect();
    (input, row.clone(), bag["inventory"].clone())
}

fn request(body:Value)->Value {
    execute_json(&body.to_string()).unwrap()
}

fn near(value:&Value, expected:f64) {
    let actual=value.as_f64().unwrap();
    assert!((actual-expected).abs()<=1e-9*expected.abs().max(1.),"{actual} vs {expected}");
}

fn hit(input:&Value,case:&Value)->Value {
    request(json!({"operation":"hit","input":input,"skill":case["skill"],"branch":case["reaction"]}))
}

fn expect_preview(input:&Value,case:&Value,expected:f64) {
    for source in [&case["source"],&case["stateSource"]] {
        let preview=request(json!({"operation":"dsl","input":input,"source":source}));
        near(&preview["result"],expected);
    }
}

#[test]
fn treatment_recomputes_mastery_in_both_dsl_forms_and_every_sands_candidate(){
    for (case,base,per_sand,rate,fixed) in [
        (0,96.,187.,0.3629,105.93),
        (1,126.5,205.7,2.3501,692.11),
        (2,126.5,205.7,2.66,0.),
    ] {
        for build in 0..2 {
            let (input,row,items)=sample(case,build);
            let em=base+per_sand*build as f64;
            let expected=em*rate+fixed;
            let h=hit(&input,&row);
            near(&h["panel"]["elemental_mastery"],em);
            for field in ["expectation","critical","non_critical"] {
                near(&h["normal"][field],expected);
            }
            expect_preview(&input,&row,expected);
            let gain=request(json!({"operation":"gain","input":input,"source":row["source"],
                "stat":"ElementalMastery","step":23.,"count":1}));
            near(&gain["points"][0]["delta"],23.*rate*per_sand/187.);
            if build==0 {
                let best=request(json!({"operation":"search","input":input,"inventory":items,
                    "source":row["source"],"limit":2,"verify":true}));
                assert_eq!(best["rows"][0]["ids"][2],6);
                near(&best["rows"][0]["value"],(base+per_sand)*rate+fixed);
                near(&best["rows"][1]["value"],expected);
            }
        }
    }
}

#[test]
fn healing_keeps_fixed_and_earned_mastery_separate_and_rejects_locked_c4(){
    let (mut input,mut row,_)=sample(0,0);
    input["buffs"]=json!([
        {"name":"IndependentDamageMultiplier","config":{"IndependentDamageMultiplier":{"p":0}}},
        {"name":"HealingBonus","config":{"HealingBonus":{"p":35}}}
    ]);
    input["character"]["constellation"]=json!(4);
    input["character"]["skill2"]=json!(0);
    input["character"]["params"]["Ifa"]["c4_active"]=json!(true);
    input["character"]["params"]["Ifa"]["p3_active"]=json!(true);
    near(&hit(&input,&row)["normal"]["expectation"],((96.+80.+100.)*0.2016+48.15)*1.35);
    let (mut mizuki,case,_)=sample(1,0);
    mizuki["character"]["skill3"]=json!(14);
    mizuki["character"]["params"]["YumemizukiMizuki"]["talent2_rate"]=json!(0.5);
    mizuki["buffs"]=json!([{"name":"NahidaTalent1","config":{"NahidaTalent1":{"max_em":1000}}}]);
    let heal=hit(&mizuki,&case);
    near(&heal["panel"]["elemental_mastery"],(115.+50.)*1.1+250.);
    near(&heal["normal"]["expectation"],431.5*3.1008+993.61);
    row["skill"]["index"]=json!(13);
    let err=execute_json(&json!({"operation":"hit","input":mizuki,"skill":row["skill"]}).to_string()).unwrap_err();
    assert!(err.to_string().contains("C4ExtraHeal"));
}

fn bloom(em:f64,ratio:f64,c6:bool)->f64{
    let (flat,bonus,elevation)=if c6 {(8.,0.4,1.25)} else {(4.,0.,1.)};
    let body=em*ratio*(1.+(em*0.000175).min(0.14))*(1.+6.*em/(2000.+em)+bonus);
    (body+flat*em)*1.075*elevation*(1.+0.461*0.7)
}

#[test]
fn moonbloom_consumes_prayer_once_and_elevates_body_and_flat_together(){
    for (case,ratio,c6) in [(6,2.736,false),(7,2.736,true),(8,1.85,true)] {
        for build in 0..2 {
            let (input,row,items)=sample(case,build);
            let em=315.+187.*build as f64;
            let expected=bloom(em,ratio,c6);
            let h=hit(&input,&row);
            near(&h["panel"]["elemental_mastery"],em);
            near(&h["direct_moonbloom"]["expectation"],expected);
            near(&h["detail"]["flat"],em*if c6 {8.}else{4.});
            near(&h["detail"]["elevation"],if c6{0.25}else{0.});
            expect_preview(&input,&row,expected);
            let gain=request(json!({"operation":"gain","input":input,"source":row["source"],
                "stat":"ElementalMastery","step":23.,"count":1}));
            near(&gain["points"][0]["delta"],bloom(em+23.,ratio,c6)-expected);
            if build==0 {
                let search=request(json!({"operation":"search","input":input,"inventory":items,
                    "source":row["stateSource"],"limit":2,"verify":true}));
                assert_eq!(search["rows"][0]["ids"][2],6);
                near(&search["rows"][0]["value"],bloom(502.,ratio,c6));
                near(&search["rows"][1]["value"],expected);
            }
        }
    }
}

fn beam(atk:f64,em_artifact:f64,crit:f64,ratio:f64)->f64{
    let mastery=em_artifact+(atk*0.08).min(160.);
    atk*ratio*(1.+6.*mastery/(2000.+mastery))*(1.+(atk*0.00007).min(0.14))*0.9*(1.+crit*0.5)
}

#[test]
fn one_sandrone_declaration_can_read_two_branches_even_in_a_state(){
    let (mut input,conduct,inventory)=sample(9,0);
    let (_,swirl,_)=sample(10,0);
    input["artifacts"]=json!([]);
    for (case,ratio) in [(&conduct,1.615),(&swirl,2.4225)]{
        let value=beam(527.03,0.,0.242,ratio);
        let h=hit(&input,case);
        near(&h["panel"]["elemental_mastery"],42.1624);
        near(&h[case["reaction"].as_str().unwrap()]["expectation"],value);
        expect_preview(&input,case,value);
    }
    let source="state bare = {buffs: []}\ndmg ray = Sandrone.ChargedRayStellar @bare\nresult = ray.direct_stellarswirl.e + ray.direct_stellarconduct.e";
    let combined=1.615+2.4225;
    let dsl=request(json!({"operation":"dsl","input":input,"source":source}));
    near(&dsl["result"],beam(527.03,0.,0.242,combined));
    let gain=request(json!({"operation":"gain","input":input,"source":source,"stat":"ATKFixed","step":100.,"count":1}));
    near(&gain["points"][0]["delta"],beam(627.03,0.,0.242,combined)-beam(527.03,0.,0.242,combined));
    let search=request(json!({"operation":"search","input":input,"source":source,"inventory":inventory,"limit":2,"verify":true}));
    assert_eq!(search["rows"].as_array().unwrap().len(),2);
    for row in search["rows"].as_array().unwrap() {
        // Both builds keep Gladiator's two-piece ATK. Its four-piece normal
        // bonus and the Cryo goblet do not enter either direct stellar hit.
        let (atk,em)=if row["ids"][2]==3 {(527.03*1.646+311.,0.)}else{(527.03*1.18+311.,187.)};
        near(&row["value"],beam(atk,em,0.553,combined));
    }
}

#[test]
fn sandrone_five_pairs_keep_their_own_level_constellation_and_tactics(){
    let (mut input,mut row,_)=sample(9,0);
    input["artifacts"]=json!([]);
    input["character"]["constellation"]=json!(6);
    input["character"]["skill1"]=json!(0);
    input["character"]["skill2"]=json!(14);
    input["character"]["skill3"]=json!(9);
    input["enemy"]=json!({"cryo_res":0.3,"anemo_res":0.8});
    row["skill"]["config"]["Sandrone"]=json!({"c2_ray_stacks":3,"prism_overcharge":true,
        "burst_tactics_stacks":7,"stellarconduct_hits":12});
    for (name,conduct,swirl,cryo_ratio,wind_ratio) in [
        ("ChargedRayStellar",5,18,0.817,1.2255),
        ("SkillPrismStellar",11,19,0.513*4.,0.7695*4.),
        ("BurstBeamStellar",14,20,3.9696*1.7,5.9544*1.7),
        ("C4Resonator",15,21,1.25,1.875),
        ("C6ClusterStellar",17,22,0.8,1.2),
    ]{
        let cd=if conduct==5{1.5}else{0.5};
        let factor=527.03*1.0368921*(1.3+6.*42.1624/2042.1624)*1.2*0.7;
        for (idx,branch,ratio) in [(conduct,"direct_stellarconduct",cryo_ratio),(swirl,"direct_stellarswirl",wind_ratio)]{
            row["skill"]["index"]=json!(idx);
            row["reaction"]=json!(branch);
            let h=hit(&input,&row);
            assert_eq!(h["skill"],name);
            near(&h["detail"]["ratio"],ratio);
            near(&h[branch]["non_critical"],factor*ratio);
            near(&h[branch]["critical"],factor*ratio*(1.+cd));
            near(&h[branch]["expectation"],factor*ratio*(1.+0.242*cd));
        }
    }
}

#[test]
fn mizuki_direct_swirl_excludes_c1_reaction_flat_and_recalculates_only_convertible_mastery(){
    let (mut input,mut row,_)=sample(2,0);
    input["artifacts"]=json!([]);
    input["buffs"]=json!([
        {"name":"ElementalMastery","config":{"ElementalMastery":{"value":635}}},
        {"name":"NahidaTalent1","config":{"NahidaTalent1":{"max_em":1000}}}
    ]);
    row["reaction"]=json!("direct_stellarswirl");
    for (idx,token,ratio) in [(14,"TalentStellarSwirl",10.),(15,"C1StellarSwirl",4.)]{
        row["skill"]["index"]=json!(idx);
        let source=format!("dmg h = YumemizukiMizuki.{token}\nresult = h.direct_stellarswirl.e");
        for active in [true,false]{
            input["character"]["params"]["YumemizukiMizuki"]["c1_reaction_active"]=json!(active);
            for (enhanced,em,crit,cd,res) in [(true,1075.,0.25,1.1,1.05),(false,1000.,0.15,0.7,0.9)]{
                input["character"]["params"]["YumemizukiMizuki"]["enhanced_state"]=json!(enhanced);
                let expected=ratio*em*(1.+6.*em/(2000.+em)+0.00045*em)*res*(1.+crit*cd);
                let h=hit(&input,&row);
                near(&h["direct_stellarswirl"]["expectation"],expected);
                near(&h["detail"]["flat"],0.);
                near(&h["panel"]["critical"],crit-0.1);
                near(&h["panel"]["critical_damage"],cd-0.2);
                near(&request(json!({"operation":"dsl","input":input,"source":source}))["result"],expected);
            }
        }
    }
}

#[test]
fn ordinary_skills_share_the_defense_and_reaction_path_without_stellar_bonus(){
    for (case,index,branch,non_crit) in [
        (0,7,"normal",363.*2.4005*0.5*0.9),
        (1,16,"normal",(400.*0.8084+126.5*10.)*0.5*0.9),
        (2,9,"normal",126.5*10.*0.5*1.05),
        (6,7,"normal",440.*2.1888*1.126*0.5*1.075),
        (9,4,"normal",527.03*2.4225*0.5*0.9),
        (9,4,"melt",527.03*2.4225*0.5*0.9*1.5*(1.+25.*42.1624/(9.*1442.1624)))
    ]{
        let (mut input,mut row,_)=sample(case,0);
        input["artifacts"]=json!([]);
        row["skill"]["index"]=json!(index);
        row["reaction"]=json!(branch);
        near(&hit(&input,&row)[branch]["non_critical"],non_crit);
    }
}

#[test]
fn zero_lunar_body_preserves_the_prayer_while_other_multiplier_scopes_are_isolated(){
    let (mut input,mut row,_)=sample(7,0);
    input["character"]["skill3"]=json!(12);
    row["skill"]["config"]["Lauma"]["grass_count"]=json!(3);
    input["buffs"]=json!([{"name":"MoonReactionDamageMultiplier","config":{"MoonReactionDamageMultiplier":{"p":0}}}]);
    near(&hit(&input,&row)["direct_moonbloom"]["non_critical"],315.*8.723*1.075*1.25);
    input["character"]["params"]["Lauma"]["pale_hymn_active"]=json!(false);
    near(&hit(&input,&row)["direct_moonbloom"]["non_critical"],0.);
    input["buffs"]=json!([]);
    near(&hit(&input,&row)["direct_moonbloom"]["non_critical"],
        315.*2.736*3.*1.055125*(1.4+6.*315./2315.)*1.075*1.25);

    let (mut input,conduct,_)=sample(9,0);
    let (_,swirl,_)=sample(10,0);
    input["artifacts"]=json!([]);
    input["buffs"]=json!([
        {"name":"IndependentDamageMultiplier","config":{"IndependentDamageMultiplier":{"p":0}}},
        {"name":"StellarSwirlDamageMultiplier","config":{"StellarSwirlDamageMultiplier":{"p":150}}},
        {"name":"StellarConductBaseMultiplier","config":{"StellarConductBaseMultiplier":{"value":0.7}}}
    ]);
    near(&hit(&input,&conduct)["direct_stellarconduct"]["expectation"],beam(527.03,0.,0.242,1.615)*1.7);
    near(&hit(&input,&swirl)["direct_stellarswirl"]["expectation"],beam(527.03,0.,0.242,2.4225)*1.5);
}

fn naked(name:&str,weapon:&str,co:u8,params:Value)->Value{
    json!({
        "character":{"name":name,"level":90,"ascend":false,"constellation":co,
            "skill1":9,"skill2":9,"skill3":9,"params":{(name):params}},
        "weapon":{"name":weapon,"level":90,"ascend":false,"refine":1,"params":"NoConfig"},
        "buffs":[],"artifacts":[],"enemy":null,"artifact_config":null
    })
}

fn attack(input:&Value,index:usize,branch:&str,config:Value)->Value{
    request(json!({"operation":"hit","input":input,"skill":{"index":index,"config":config},"branch":branch}))
}

#[test]
fn odette_splendor_changes_crit_independent_body_and_self_elevation(){
    for (co,stacks,atk,res,elevation) in [(0,4.,519.85,0.9,1.),(6,6.,738.187,1.05,1.45)] {
        let input=naked("Odette","DullBlade",co,json!({
            "radiance_mode":2,"marvelous_splendor_stacks":6,"snow_swan_dream":true,"solo_dance_double":true
        }));
        for (i,branch,ratio,base) in [(12,"direct_stellarconduct",5.5037,0.),(13,"direct_stellarswirl",8.2555,atk*0.00007)] {
            let h=attack(&input,i,branch,json!("NoConfig"));
            near(&h["panel"]["atk"],atk);
            near(&h[branch]["expectation"],atk*ratio*(1.+base)*(1.5+0.15*stacks)*res*elevation*(1.+0.05*0.884));
        }
        near(&attack(&input,10,"normal",json!("NoConfig"))["normal"]["non_critical"],atk*1.9454*0.5*res);
    }
}

#[test]
fn ice_condensation_reads_the_travelers_own_ratio_and_keeps_its_base_addition_after_k(){
    for (role,ratio) in [("AetherCryo",1.2002),("LumineCryo",1.428)] {
        let atk=492.28;
        let em=atk*0.08+120.;
        let mut input=naked(role,"DullBlade",2,json!({"cold_glow_stacks":8,"radiance_mode":1,"c2_em_state":2}));
        let config=json!({(role):{"e_infusion":true}});
        for (mode,branch) in [(1,"direct_stellarconduct"),(2,"direct_stellarswirl")] {
            input["character"]["params"][role]["radiance_mode"]=json!(mode);
            for m in [0.,1.,2.]{
                input["buffs"]=if mode==1{
                    json!([{"name":"StellarConductBaseMultiplier","config":{"StellarConductBaseMultiplier":{"value":m-1.}}}])
                }else{
                    json!([{"name":"StellarSwirlDamageMultiplier","config":{"StellarSwirlDamageMultiplier":{"p":m*100.}}}])
                };
                let h=attack(&input,16,branch,config.clone());
                let body=if mode==1{ratio*m+1.4}else{(ratio+1.4)*m};
                let expected=atk*body*(1.+0.000035*atk)*(1.+6.*em/(2000.+em))*0.9;
                near(&h[branch]["non_critical"],expected);
                near(&h["panel"]["elemental_mastery"],em);
                near(&h["detail"]["base_addend"],1.4*atk);
                let source=format!("dmg c = {role}.ChargedIceCondensation2({{e_infusion:true}})\nresult = c.{branch}.n");
                near(&request(json!({"operation":"dsl","input":input,"source":source}))["result"],expected);
            }
        }
        input["buffs"]=json!([]);
        input["character"]["params"][role]["radiance_mode"]=json!(0);
        near(&attack(&input,16,"normal",config)["normal"]["non_critical"],atk*(ratio+1.4)*0.45);
    }
}

#[test]
fn qiqi_healing_uses_attack_and_keeps_its_owner_bonus(){
    let mut input=naked("Qiqi","DullBlade",0,json!({"stellar_conduct_state":true}));
    for (index,ratio,fixed) in [(13,0.1901,148.),(14,1.2528,991.),(18,1.62,1270.)] {
        let h=attack(&input,index,"normal",json!("NoConfig"));
        near(&h["normal"]["expectation"],(472.*ratio+fixed)*1.222);
        assert_eq!(h["kind"],"heal");
    }
    input["character"]["constellation"]=json!(2);
    let q=attack(&input,19,"direct_stellarconduct",json!("NoConfig"));
    // Current single-character source uses a flat 0.5. Team C2 has a
    // different effect type. Keep the discrepancy visible in branches.md.
    near(&q["panel"]["atk"],472.5);
    near(&q["direct_stellarconduct"]["expectation"],472.5*5.352*0.9*1.025);
}

#[test]
fn yae_separates_sakura_defense_ignore_burst_toggle_and_stellar_critical_damage(){
    let input=naked("YaeMiko","ApprenticesNotes",6,json!({"sakura_level":4,"stellar_conduct_state":true}));
    let config=json!({"YaeMiko":{"c4_q_buff":true}});
    let e=attack(&input,7,"normal",config.clone());
    near(&e["normal"]["non_critical"],525.*1.0921*1.3*0.9/1.4);
    let q=attack(&input,11,"normal",config.clone());
    near(&q["normal"]["non_critical"],525.*4.68*2.*0.9/2.);
    for (idx,ratio) in [(14,0.5),(16,2.)]{
        let h=attack(&input,idx,"direct_stellarconduct",config.clone());
        near(&h["direct_stellarconduct"]["expectation"],525.*ratio*(1.+1200./2200.)*0.9*(1.+0.242*2.5));
    }
    let source="dmg turret = YaeMiko.E1\ndmg burst = YaeMiko.Q1({c4_q_buff:true})\nresult = turret.normal.n + burst.normal.n";
    let result=request(json!({"operation":"dsl","input":input,"source":source}));
    near(&result["result"],525.*1.0921*1.3*0.9/1.4+525.*4.68*0.9);
}

#[test]
fn mitya_uses_live_beacons_mode_and_field_for_em_based_stellar_skills(){
    let mut input=naked("Mitya","ApprenticesNotes",6,json!({
        "core_mode":1,"beacons":5,"crit_stacks":4,"on_field":false,"polestar":true,"field_hits":2
    }));
    let em=100.+5.*30.+123.;
    let body=em*1.5*(1.+em*0.00028)*(1.+6.*em/(2000.+em))*1.2*1.05;
    for (index,ratio) in [(12,1.44),(13,1.656*5.),(15,3.)]{
        let h=attack(&input,index,"direct_stellarconduct",json!("NoConfig"));
        near(&h["panel"]["elemental_mastery"],em);
        near(&h["direct_stellarconduct"]["expectation"],body*ratio*1.15*(1.+0.25*0.884));
    }
    near(&attack(&input,11,"normal",json!("NoConfig"))["normal"]["non_critical"],
        448.*1.296*1.15*1.3*1.05*0.5);
    input["character"]["params"]["Mitya"]["core_mode"]=json!(2);
    input["character"]["params"]["Mitya"]["on_field"]=json!(true);
    let em=334.;
    let h=attack(&input,8,"direct_stellarconduct",json!("NoConfig"));
    near(&h["direct_stellarconduct"]["expectation"],
        em*4.032*1.5*(1.+em*0.00028)*(1.+6.*em/(2000.+em))*1.2*1.05*(1.+0.25*1.284));
    near(&attack(&input,14,"normal",json!("NoConfig"))["normal"]["non_critical"],
        (448.*6.0048+em*12.0096)*1.3*1.05*0.5);
}
