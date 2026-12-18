use super::*;

/// Named goals only describe which skill results and panel quantities to
/// combine. The DSL binder resolves branches and parameters on the same input
/// as handwritten scripts, once per search.
struct Recipe<'a> {
    input: &'a Input,
    params: &'a Value,
    declarations: Vec<String>,
}
impl Recipe<'_> {
    fn branch(&mut self, token: &str, field: &str) -> String {
        format!("{}.{field}.e", self.h(token))
    }
    fn catalyze(&mut self, token: &str, args: Value, branch: &str, rate: f64) -> String {
        let h = self.with(token, args);
        format!("({h}.n.e+{rate}*({h}.{branch}.e-{h}.n.e))")
    }
    fn mix(&mut self, token: &str, args: Value) -> String {
        let hit = self.with(token, args);
        self.amplify(&hit)
    }
    fn sum(&mut self, tokens: &[&str]) -> String {
        tokens
            .iter()
            .map(|t| self.normal(t))
            .collect::<Vec<_>>()
            .join("+")
    }
    fn n(&self, key: &str) -> f64 {
        self.params[key].as_f64().expect("numeric target field")
    }
    fn h(&mut self, token: &str) -> String {
        self.with(token, Value::Null)
    }
    fn with(&mut self, token: &str, args: Value) -> String {
        let options = if args.is_null() {
            String::new()
        } else {
            format!("({args})")
        };
        let decl = format!("{}.{}{}", self.input.character.name, token, options);
        let index = if let Some(i) = self.declarations.iter().position(|d| *d == decl) {
            i
        } else {
            self.declarations.push(decl);
            self.declarations.len() - 1
        };
        format!("h{index}")
    }
    fn normal(&mut self, token: &str) -> String {
        format!("{}.n.e", self.h(token))
    }
    fn configured(&mut self, token: &str, args: Value) -> String {
        format!("{}.n.e", self.with(token, args))
    }
    fn charge(&self, expr: &str) -> String {
        format!("min(recharge,{})*({expr})", self.n("recharge_demand"))
    }
    fn recharge_ratio(&self) -> String {
        let gate = self.n("recharge_demand");
        format!("min(recharge/{gate},1)")
    }
    fn amplify(&self, h: &str) -> String {
        let m = self
            .params
            .get("melt_rate")
            .and_then(Value::as_f64)
            .unwrap_or(0.);
        let v = self
            .params
            .get("vaporize_rate")
            .and_then(Value::as_f64)
            .unwrap_or(0.);
        let mut terms = vec![format!("{}*{h}.n.e", (1. - v - m).max(0.))];
        if v != 0. {
            terms.push(format!("{v}*{h}.v.e"));
        }
        if m != 0. {
            terms.push(format!("{m}*{h}.m.e"));
        }
        format!("({})", terms.join("+"))
    }
    fn finish(self, expr: &str) -> String {
        let mut lines = Vec::new();
        for key in [
            "atk",
            "hp",
            "def",
            "em",
            "em_all",
            "recharge",
            "crit0",
            "cd0",
            "heal",
            "base_atk",
            "noblesse_four",
            "clam_four",
            "viridescent_four",
            "crit_pyro",
            "crit_attacking",
            "crit_charged",
            "crit_burst",
            "extra_geo",
            "extra_lunar_crystallize",
            "fury_four",
            "pavilion_four",
            "nicole_grant",
        ] {
            if expr
                .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                .any(|v| v == key)
            {
                lines.push(format!("prop {key} = {}.{key}", self.input.character.name));
            }
        }
        for (i, def) in self.declarations.iter().enumerate() {
            lines.push(format!("dmg h{i} = {def}"));
        }
        lines.push(format!("result = {expr}"));
        lines.join("\n")
    }
}

pub(super) fn source(input: &Input, goal: &Value) -> Result<String> {
    input.validate()?;
    let (name, params) = options(input, goal)?;
    let mut s = Recipe {
        input,
        params,
        declarations: vec![],
    };
    let co = input.character.constellation;
    let value = match name {
        "MaxATK" => "atk".into(),
        "MaxDEF" | "XilonenDefault" => "def".into(),
        "MaxHP" | "VodyanitsaMaxHP" => "hp".into(),
        "MaxEM" => "em_all".into(),
        "MaxRecharge" => "recharge".into(),
        "MonaDefault" | "XingqiuDefault" | "ZhongliDefault" | "GorouDefault" => {
            let q = s.normal(if name == "GorouDefault" { "Q2" } else { "Q1" });
            s.charge(&q)
        }
        "YunjinDefault" => s.charge("def"),
        "SigewinneDefault" => s.normal("Q1"),
        "VodyanitsaDefault" => s.configured("Burst", json!({"low_hp_heal":false})),
        "BarbaraDefault" => format!(
            "{}*(23.467/max(20,80/(2.3*recharge))+25.99/32)",
            s.normal("EHeal1")
        ),
        "TartagliaDefault" => format!("10*{}+{}", s.normal("ENormal1"), s.normal("QRiptideBlast")),
        "NeuvilletteDefault" => s.configured("Charged2", json!({"talent1_stack":3})),
        "FurinaDefault" => s.configured(
            "E2",
            json!({"hp_above50_count":3,"c6_after_e":true,"c6_pneuma":true}),
        ),
        "KamisatoAyatoDefault" => s.configured("ENormal1", json!({"e_stack":4,"in_q":true})),
        "MualaniDefault" => {
            let h = s.h(if co >= 1 { "A_C1" } else { "A_Stack4" });
            s.amplify(&h)
        }
        "YelanDefault" => {
            let h = s.h("Q2");
            s.charge(&s.amplify(&h))
        }
        "ChioriDefault" => s.normal("E1"),
        "NingguangDefault" => s.normal("Charged1"),
        "AratakiIttoDefault" => s.configured("KesagiriCombo", json!({"after_q":true})),
        "NoelleDefault" => s.configured("Normal1", json!({"after_q":true})),
        "SangonomiyaKokomiDefault" => format!(
            "{}+clam_four*10000/3.5",
            s.configured("Normal1", json!({"after_q":true}))
        ),
        "NaviaDefault" => s.configured(
            "E1",
            json!({"after_e":true,"shard_count":6,"strike11":true}),
        ),
        "AlbedoDefault" => {
            let mut hit = |token| s.normal(token);
            format!(
                "14*{}+{}+7*{}",
                hit("ETransientBlossom"),
                hit("Q1"),
                hit("QFatalBlossom")
            )
        }
        "AloyDefault" => s.configured("Normal11", json!({"coil_count":4})),
        "AnastasyaDefault" => {
            let p = &input.character.params["Anastasya"];
            let token = if p["protection"] == 2 {
                "Judgment3"
            } else {
                "Return"
            };
            let kind = if p["radiance"] == 2 {
                "direct_stellarswirl"
            } else {
                "direct_stellarconduct"
            };
            format!("{}.{kind}.e", s.h(token))
        }
        "ChongyunDefault" => format!(
            "(7+0.384*noblesse_four)*({}/15+{}/max(12,40/((4/15+0.2)*recharge)))",
            s.normal("E1"),
            s.normal("Q1")
        ),
        "CitlaliDefault" => s.normal("E2"),
        "DionaDefault" | "QiqiDefault" => {
            let h = s.normal(if name == "QiqiDefault" {
                "EHeal2"
            } else {
                "QHeal"
            });
            s.charge(&h)
        }
        "MikaDefault" => {
            let h = s.normal("QHeal1");
            s.charge(&format!("{h}*max(0.01,min(crit0,{}))", s.n("crit_demand")))
        }
        "EscoffierDefault" => format!("21*{}+{}", s.normal("EFrostyParfait"), s.normal("Q1")),
        "EulaDefault" => {
            let conf = json!({"lightfall_stack":if co<6{10}else{20}});
            format!(
                "{}+25*{}",
                s.configured("QLightfall", conf.clone()),
                s.configured("Normal1", conf)
            )
        }
        "FreminetDefault" => format!(
            "{}+{}",
            s.configured("EShatter3Cryo", json!({"talent2_rate":1})),
            s.configured("EShatter3Physical", json!({"talent2_rate":1}))
        ),
        "GanyuDefault" => format!(
            "0.8*{}+1.2*{}+{}",
            s.mix("Charged3", json!({"talent1_rate":1})),
            s.mix("Charged4", json!({"talent1_rate":1})),
            s.mix("Q1", Value::Null)
        ),
        "KaeyaDefault" => format!("min(recharge,1.4)*{}", s.mix("Q1", Value::Null)),
        "KamisatoAyakaDefault" | "KamisatoAyakaDps" => {
            let mut hit = |key| s.configured(key, json!({"after_dash":true,"use_c6":false}));
            let (a, b, q) = (hit("Normal1"), hit("ChargedTimes3"), hit("Q1"));
            if name == "KamisatoAyakaDefault" {
                format!("{}+{a}+0.3*{b}", s.charge(&q))
            } else {
                let e = hit("E1");
                let energy = if input.weapon.name == "AmenomaKageuchi" {
                    4.5 + 1.5 * f64::from(input.weapon.refine)
                } else {
                    0.
                };
                // Three bursts. Each cycle waits until the first 6.66 s
                // block strictly past the recharge interval.
                let blocks = format!("(3*(1+floor(max(20,80/(2.115*recharge+{energy}))/6.66)))");
                let skills = format!("floor({blocks}/2)");
                format!("((4.9219*{a}+{b})*{blocks}+{e}*{skills}+61.5*{q})/(6.66*{blocks}+2.53*{skills}+7.98)")
            }
        }
        "ShenheDefault" => {
            let r = s.n("recharge_demand");
            format!(
                "({}+13.26*atk)*(1+0.33*min(recharge,{r})/{r})",
                s.normal("Q1")
            )
        }
        "RosariaDefault" => format!("ln({})*(1+0.15*1.8/(1+0.7*1.8))", s.mix("Q11", Value::Null)),
        "SkirkDefault" => format!(
            "5*{}+{}+4*({})",
            s.normal("BurstSlash"),
            s.sum(&["BurstFinalSlash", "SkillCharged"]),
            s.sum(&["Skill1", "Skill2", "Skill3", "Skill4", "Skill5"])
        ),
        "WriothesleyDefault" => {
            let conf = json!({"under_chilling_penalty":true});
            format!(
                "6.3886*{}+{}*{}",
                s.mix("Normal1", conf.clone()),
                s.n("punch_ratio"),
                s.mix("ChargedTalent1", conf)
            )
        }
        "AmberDefault" => s.normal("Charged2"),
        "ArlecchinoDefault" => s.mix("Normal1", json!({"bond_of_life":0.65})),
        "BennettDamage" | "BennettDefault" => {
            let ratio = [
                0.56, 0.602, 0.644, 0.7, 0.742, 0.784, 0.84, 0.896, 0.952, 1.008, 1.064, 1.12,
                1.19, 1.26, 1.33,
            ][input.character.skill3]
                + if co >= 1 { 0.2 } else { 0. };
            if name == "BennettDefault" {
                let heal = s.normal("QHeal");
                s.charge(&format!("({ratio}*base_atk+140*noblesse_four)*1000+{heal}"))
            } else {
                let share = s.n("other_dmg_ratio");
                let demand = s.n("recharge_demand");
                let r = format!("(min(recharge,{demand})/{demand})");
                format!("{r}*{}*(1-{share})+(1+{r}*base_atk*{ratio}/800+0.2*noblesse_four)*20000*{share}",s.normal("Q1"))
            }
        }
        "DilucDefault" => format!(
            "3.4*{}+2.5*{}",
            s.mix("E1", json!({"pyro":true})),
            s.mix("Q1", json!({"pyro":true}))
        ),
        "HuTaoDefault" => s.mix("Charged", json!({"after_e":true})),
        "GamingDefault" => s.mix("E1", json!({"pyro":true})),
        "KleeDefault" => {
            let q = s.normal("Q1");
            let charged = s.normal(if input.character.talent1() {
                "ChargedWithTalent"
            } else {
                "Charged"
            });
            format!("2.4*{}+0.9*{charged}", s.charge(&q))
        }
        "LyneyDefault" => s.configured(
            "A1",
            json!({"prop_stack":5,"under_pyro":true,"pyro_count":1}),
        ),
        "MavuikaDefault" => s.configured("ECharged1", json!({"after_q":true})),
        "ThomaDefault" => s.charge("hp"),
        "XianglingDefault" => {
            let body = s.mix("Q4", Value::Null);
            let extra = s.h("transformative");
            s.charge(&format!("{body}+{extra}.overload*{}", s.n("overload_rate")))
        }
        "XinyanDamage" => s.configured("Charged1", json!({"shield_rate":0.7})),
        "XinyanDefault" => {
            let share = s.n("damage_demand");
            let demand = s.n("recharge_demand");
            let r = format!("(min(recharge,{demand})/{demand})");
            format!(
                "(1+0.2*noblesse_four)*{r}*({r}*{}*{share}+def*10*(1-{share}))",
                s.normal("Q1")
            )
        }
        "YanfeiDefault" => {
            let mut hit = |t| s.configured(t, json!({"after_q":true}));
            format!(
                "{}+min(1,crit0+crit_attacking+crit_pyro+crit_charged)*{}",
                hit("Charged5"),
                hit("DmgTalent2")
            )
        }
        "YoimiyaDefault" => s.mix("Normal1", json!({"after_e":true})),
        "DurinDefault" => format!(
            "{}+{}+8*({}+{})+{}",
            s.mix("EBlack1", Value::Null),
            s.mix("QBlack1", Value::Null),
            s.mix("QBlackDragon", Value::Null),
            s.normal("QBlackDragon"),
            s.sum(&["EBlack2", "EBlack3", "QBlack2", "QBlack3"])
        ),
        "BeidouDefault" => {
            let h = s.catalyze("E3", Value::Null, "aggravate", s.n("aggravate_rate"));
            format!("min(1,0.8+(recharge-1)/3)*{h}")
        }
        "ClorindeDefault" => s.configured("E11", json!({"bond_of_life":1})),
        "DanicaDefault" => {
            let p = &input.character.params["Danica"];
            let token = if p["form"] == 1 {
                "Guard"
            } else if p["form"] == 2 {
                "Clean"
            } else if p["radiance"] == true {
                "BurstFirstStar"
            } else {
                "Skill"
            };
            if p["radiance"] == true {
                s.branch(token, "direct_stellarconduct")
            } else {
                s.normal(token)
            }
        }
        "FischlDefault" => format!(
            "{}+{}*{}.hyperbloom",
            s.catalyze("E1", Value::Null, "aggravate", s.n("aggravate_rate")),
            s.n("hyperbloom_rate"),
            s.h("transformative")
        ),
        "IneffaDefault" => format!(
            "{}+{}",
            s.normal("VilkitaDischarge"),
            s.branch("TalentOverclocking", "direct_moonelectro")
        ),
        "KeqingDefault" => {
            let rate = s.n("aggravate_rate");
            let mut h = |t| s.catalyze(t, json!({"after_e":true}), "aggravate", rate);
            format!("3.906*{}+1.6752*{}", h("Q2"), h("Charged11"))
        }
        "KujouSaraDamage" => s.normal("Q1"),
        "KujouSaraDefault" => {
            let share = [
                0.4296, 0.4618, 0.494, 0.537, 0.5692, 0.6014, 0.6444, 0.6874, 0.7303, 0.7733,
                0.8162, 0.8592, 0.9129, 0.9666, 1.0203,
            ][input.character.skill2];
            format!(
                "floor(recharge)*1200*(160*noblesse_four+{share}*base_atk)+{}",
                s.normal("Q1")
            )
        }
        "KukiShinobuDefault" => format!(
            "{}*{}+{}*{}",
            s.n("e_ratio"),
            s.normal("E2"),
            1. - s.n("e_ratio"),
            s.normal("Q1")
        ),
        "LisaDefault" => {
            let hit = s.normal("E1");
            s.charge(&hit)
        }
        "MityaDefault" => s.branch(
            if input.character.params["Mitya"]["core_mode"] == 1 {
                "OverflowStellar"
            } else {
                "GradientStellar"
            },
            "direct_stellarconduct",
        ),
        "RaidenShogunDefault" => {
            let hit = s.configured("Q1", json!({"under_e":true,"resolve_stack":40}));
            s.charge(&hit)
        }
        "RazorDefault" => s.normal("Normal1"),
        "SethosDefault" => s.normal("Charged3"),
        "ValeriyDefault" => s.normal("Mortar"),
        "VaresaDefault" => s.normal("PassionPlunging3"),
        "OroronDefault" => s.configured("Passive1", json!({"c1_nightming":true})),
        "YaeMikoSakuraStellar" => format!(
            "3*{}+{}",
            s.normal(if co >= 2 { "E4" } else { "E3" }),
            s.branch("A4LightningStellar", "direct_stellarconduct")
        ),
        "YaeMikoDefault" => {
            let rate = s.n("aggravate_rate");
            let mut terms = vec![format!(
                "12*{}",
                s.catalyze("E3", Value::Null, "aggravate", rate / 3.)
            )];
            if params["combo"] == 1 {
                for t in ["Normal1", "Normal2", "Normal3"] {
                    terms.push(format!(
                        "6*{}",
                        s.catalyze(t, Value::Null, "aggravate", rate / 2.)
                    ));
                }
            }
            // Older presets allow ratios up to four. This target models
            // at most 48 hyperblooms across the full rotation.
            let hb = s.n("hyperbloom_rate").min(1.);
            let r = s.n("recharge_requirement");
            format!(
                "min(recharge,{r})*({}+48*{hb}*{}.hyperbloom)",
                terms.join("+"),
                s.h("transformative")
            )
        }
        "EmilieDefault" => s.configured(
            "E2",
            json!({"enemy_burn":true,"c2_res_minus":true,"use_c6":true}),
        ),
        "KinichDefault" => s.normal("E2"),
        "AlhaithamDefault" => {
            let rate = s.n("spread_ratio");
            let mut terms = Vec::new();
            for (token, field, count) in [
                ("Charged11", "charged_ratio", 2.),
                ("E2", "e_ratio", 1.),
                ("Q1", "q_ratio", 1.),
            ] {
                terms.push(format!(
                    "{}*{}",
                    count * s.n(field),
                    s.catalyze(token, json!({"under_e":true}), "spread", rate)
                ));
            }
            terms.join("+")
        }
        "NahidaDefault" => {
            let pyro = s.n("pryo_teammate_count");
            let e = s.catalyze(
                "E3",
                json!({"q_bonus":pyro>0.,"q_bonus_count":pyro.clamp(1.,2.) as u8}),
                "spread",
                s.n("spread_rate"),
            );
            let trans = s.h("transformative");
            format!(
                "({e}+{}*{trans}.bloom+{}*{trans}.burning)*min(em_all,{})",
                s.n("bloom_count"),
                4. * s.n("burn_duration"),
                s.n("em_requirement").max(1.)
            )
        }
        "TighnariDefault" => {
            let r = s.n("spread_rate");
            let combo = if co == 6 {
                s.catalyze("ChargedC6", Value::Null, "spread", r)
            } else {
                "0".into()
            };
            let mut h = |name| s.catalyze(name, Value::Null, "spread", r);
            let (charge, cluster, q1, q2, e) =
                (h("Charged3"), h("Charged4"), h("Q1"), h("Q2"), h("E1"));
            format!(
                "3*({charge}+{cluster}+3*{}+{combo})+2*({q1}+{q2})+4*({})+{e}",
                s.normal("Charged4"),
                s.sum(&["Q1", "Q2"])
            )
        }
        "AetherDendroDefault" | "LumineDendroDefault" => {
            s.catalyze("Lamp", Value::Null, "spread", s.n("spread_rate"))
        }
        "FaruzanDamage" => {
            let hit = s.configured("Q1", json!({"talent2_ratio":1}));
            s.charge(&hit)
        }
        "JeanDefault" => {
            let w = s.n("damage_weight");
            let body = format!(
                "{}*{}+{}*{}",
                s.normal("Q1"),
                w * 1.8,
                s.normal("QHeal1"),
                (1. - w) * 1.3
            );
            s.charge(&body)
        }
        "KaedeharaKazuhaDefault" => s.charge("(1+0.0004*em_all/1.5)*(1+0.167*viridescent_four)"),
        "KaedeharaKazuhaDamage" => {
            let r = s.n("recharge_demand");
            let extra = if input.character.talent2() {
                "(1+em_all*0.0004/1.8)"
            } else {
                "1"
            };
            format!(
                "(5*{}+{}+{}*{}.swirl_pyro)*(min(recharge,{r})/{r}+{}*{extra})",
                s.normal("Q2"),
                s.configured("PlungingE2", json!({"after_e_or_q":co>=6})),
                s.n("swirl_rate") * 6.,
                s.h("transformative"),
                s.n("other_dmg_ratio")
            )
        }
        "LanyanDefault" => s.normal("E1"),
        "SayuDefault" => {
            let h = s.normal("Q2");
            s.charge(&h)
        }
        "ShikanoinHeizouDefault" | "XianyunDefault" => s.normal("E4"),
        "SucroseDefault" => s.charge("(1+0.278*viridescent_four)*em_all"),
        "VentiDefault" => format!(
            "({}+{}*{}.swirl_pyro)*(1+0.278*viridescent_four)",
            s.normal("Q1"),
            2. * s.n("swirl_rate"),
            s.h("transformative")
        ),
        "VesnaDefault" => s.normal("Burst"),
        "XiaoDefault" => s.configured(
            "Plunging1",
            json!({"after_q":true,"talent1_stack":2.5,"talent2_stack":0}),
        ),
        "YumemizukiMizukiDefault" => "em_all".into(),
        "ChascaSimple" => s.normal("E3"),
        "AinoDefault" => format!("{}*{}^4", s.normal("Q1"), s.recharge_ratio()),
        "ManekinaAnemoDefault"
        | "ManekinaGeoDefault"
        | "ManekinaHydroDefault"
        | "ManekinaPyroDefault"
        | "ManekinaElectroDefault"
        | "ManekinaDendroDefault"
        | "ManekinaCryoDefault" => s.normal("QDmg1"),
        "SandroneDefault" => s.branch("ChargedRayStellar", "direct_stellarconduct"),
        "OdetteDefault" => s.branch("CodaStellarConduct", "direct_stellarconduct"),
        "LinneaDefault" => s.branch("EMega", "direct_mooncrystallize"),
        "ZibaiDefault" => format!(
            "{}+{}+{}",
            s.sum(&[
                "IntervalNormal1",
                "IntervalNormal2",
                "IntervalNormal3",
                "IntervalNormal3",
                "IntervalNormal4",
                "Kick1"
            ]),
            s.branch("IntervalExtra", "direct_mooncrystallize"),
            s.branch("Kick2", "direct_mooncrystallize")
        ),
        "FlinsDefault" => {
            let mut output = s.sum(&[
                "NorthlandSpearstorm",
                "FlameNormal1",
                "FlameNormal2",
                "FlameNormal3",
                "FlameNormal4",
                "FlameNormal5",
            ]);
            output += &format!("+{}", s.branch("SymphonyMoonelectro", "direct_moonelectro"));
            if params["full_moon"] == true {
                output += &format!(
                    "+{}",
                    s.branch("SymphonyExtraMoonelectro", "direct_moonelectro")
                );
            }
            output
        }
        "NeferDefault" => {
            let mut hits = vec![s.normal("IllusionSelf1"), s.normal("IllusionSelf2")];
            for key in ["IllusionShadow1", "IllusionShadow2", "IllusionShadow3"] {
                hits.push(s.branch(key, "direct_moonbloom"));
            }
            format!(
                "2*{}+6*({})+{}",
                s.normal("Skill"),
                hits.join("+"),
                s.sum(&["Burst1", "Burst2"])
            )
        }
        "ColumbinaDefault" => {
            let mut terms = vec![
                s.normal("EDmg"),
                s.normal("QDmg"),
                format!("12*{}", s.normal("EContinuous")),
            ];
            for (skill, reaction, w) in [
                ("EInterferenceCharged", "moonelectro", 4.),
                ("EInterferenceBloom", "moonbloom", 20.),
                ("EInterferenceCrystallize", "mooncrystallize", 4.),
            ] {
                let weight = s.n(&format!("{reaction}_ratio")) * w;
                terms.push(format!(
                    "{weight}*{}",
                    s.branch(skill, &format!("direct_{reaction}"))
                ));
            }
            format!("({})*{}", terms.join("+"), s.recharge_ratio())
        }
        "IllugaDefault" => format!(
            "(extra_geo+extra_lunar_crystallize)*min(1,recharge/{})",
            s.n("recharge_requirement")
        ),
        "YumemizukiMizukiStellarSwirl" => s.branch(
            if params["mode"] == 0 {
                "TalentStellarSwirl"
            } else {
                "C1StellarSwirl"
            },
            "direct_stellarswirl",
        ),
        "SandroneStellarSwirl" => {
            let t = [
                "ChargedRayStellar",
                "SkillPrismStellar",
                "BurstBeamStellar",
                "C4Resonator",
                "C6ClusterStellar",
            ][params["mode"].as_u64().unwrap() as usize];
            let mut cfg = params.clone();
            cfg.as_object_mut().unwrap().remove("mode");
            format!("{}.direct_stellarswirl.e", s.with(t, cfg))
        }
        "AetherCryoDefault" | "LumineCryoDefault" => {
            let c = &input.character.params[&input.character.name];
            let (charge, burst, rx) = match c["radiance_mode"].as_u64() {
                Some(0) => ("Charged", "Burst", "normal"),
                Some(1) => (
                    "ChargedIceCondensation",
                    "StellarBurst",
                    "direct_stellarconduct",
                ),
                Some(2) => (
                    "ChargedIceCondensation",
                    "StellarSwirlBurst",
                    "direct_stellarswirl",
                ),
                _ => {
                    return Err(Failure::unsupported(
                        "character.radiance_mode",
                        &c["radiance_mode"],
                    ))
                }
            };
            let times = if c["cold_glow_stacks"].as_u64().is_some_and(|n| n >= 8) {
                5
            } else {
                3
            };
            let mut h = |t: &str| s.with(t, json!({"e_infusion":true}));
            format!(
                "3*({}.n.e+{}.n.e)+{}.n.e+{}.{rx}.e+{}.{rx}.e+{times}*{}.{rx}.e",
                h("Normal1"),
                h("Normal2"),
                h("Plunging2"),
                h(&format!("{charge}1")),
                h(&format!("{charge}2")),
                h(burst)
            )
        }
        "NilouDefault" => {
            let base = crate::reaction::level_base(input.character.level)
                * 2.
                * crate::reaction::resistance(input.resistance(crate::timeline::Element::Dendro));
            let em = s.n("other_em") + 100.;
            let team = base * s.n("other_bloom_ratio");
            format!(
                "{}*{}+{}*{}+{}*{}.bloom+{team}*({}+min(4,max(0,floor((hp-30000)/1000)*0.009)))",
                s.n("e_ratio"),
                s.normal("E1"),
                s.n("q_ratio"),
                s.normal("Q1"),
                s.n("bloom_ratio"),
                s.h("transformative"),
                1. + 16. * em / (2000. + em)
            )
        }
        "WandererDefault" => {
            let speed =
                1. + if input.weapon.name == "TulaytullahsRemembrance" {
                    0.08 + 0.02 * f64::from(input.weapon.refine)
                } else {
                    0.
                } + if co >= 1 { 0.1 } else { 0. }
                    + s.n("spd_extra");
            let mut h = |key| {
                s.configured(
                    key,
                    json!({"e_enabled":true,"e_hydro":params["e_hydro"],"sdpoints":0}),
                )
            };
            let mut normal = format!("{}+{}+2*{}", h("Normal1"), h("Normal2"), h("Normal3"));
            if co == 6 {
                normal += &format!(
                    "+{}+{}+2*{}",
                    h("Normal1C6"),
                    h("Normal2C6"),
                    h("Normal3C6")
                );
            }
            let (charged, e, q, dash) = (h("Charged1"), h("E1"), h("Q1"), h("Dash1"));
            format!("({normal})*({speed}+0.1*pavilion_four)*{}*(5.5-0.5*pavilion_four)+pavilion_four*{charged}+{e}+{q}*{}+{dash}*{}+{}.swirl_pyro*{}",s.n("spd_comp"),s.n("q_count"),s.n("dash_count"),s.h("transformative"),s.n("swirl_count"))
        }
        "VarkaDefault" => {
            let basics = s.sum(&[
                "ModeNormal1",
                "ModeNormal2_1",
                "ModeNormal2_2",
                "ModeNormal3_1",
                "ModeNormal3_2",
                "ModeNormal4_1",
                "ModeNormal4_2",
                "ModeNormal5_1",
                "ModeNormal5_2",
                "SpecialE1",
                "SpecialE2",
            ]);
            format!(
                "({}+2*({basics}))*{}",
                s.sum(&["E", "Q1", "Q2"]),
                s.recharge_ratio()
            )
        }
        "CynoStellarConduct" => {
            let h = s.with("E3Stellar", json!({"under_judication": true}));
            format!("{h}.direct_stellarconduct.e")
        }
        "CynoDefault" => cyno(&mut s),
        "DehyaDefault" => dehya(&mut s),
        "WriothesleyStellarConductCombo" => {
            let mut parts = Vec::new();
            let boosted = json!({"under_chilling_penalty":true});
            for token in ["Normal1", "Normal2", "Normal4Div2", "Normal4Div2"] {
                parts.push(s.configured(token, boosted.clone()));
            }
            let mut stars = vec!["Normal3Stellar", "Normal5Stellar", "TianhuiVaultStellar"];
            if co >= 6 && input.character.params["Wriothesley"]["stellar_conduct_state"] == true {
                stars.extend(["Normal5C6IceConeStellar", "TianhuiVaultC6IceConeStellar"]);
            }
            for token in stars {
                let mut options = boosted.clone();
                if token == "TianhuiVaultStellar" && co >= 1 {
                    options["c1_active"] = json!(true);
                }
                parts.push(format!(
                    "{}.direct_stellarconduct.e",
                    s.with(token, options)
                ));
            }
            parts.join("+")
        }
        "LohenDefault" => format!(
            "6*{}+12*{}+{}",
            s.normal("Q1"),
            s.normal("ECarve"),
            s.sum(&[
                "CovertNormal1",
                "CovertNormal2",
                "CovertNormal3",
                "CovertNormal4",
                "CovertNormal51",
                "CovertNormal52"
            ])
        ),
        "PruneDefault" => format!(
            "atk+min(1,atk/4000)^2*({})",
            s.sum(&[
                "E1",
                "Q1",
                "Q2",
                "A1HammerPyro",
                "A1HammerHydro",
                "A1HammerCryo",
                "A1HammerElectro"
            ])
        ),
        "AlyoshaDefault" => {
            let mut tokens = vec!["QField", "QTugarin", "QTugarinHeal"];
            if co >= 4 {
                tokens.push("C4TugarinHeal");
            }
            format!(
                "{}+{}*({})",
                s.normal("EPress"),
                if co < 2 { 7 } else { 10 },
                s.sum(&tokens)
            )
        }
        "ChascaDefault" => {
            let mut terms = vec![];
            for element in ["Pyro", "Cryo", "Hydro", "Electro"] {
                let h = s.h(&format!("E4{element}"));
                terms.push(format!("{h}.n.e"));
                for branch in ["melt", "vaporize"] {
                    let field = format!("{}_{branch}_rate", element.to_lowercase());
                    if params.get(&field).is_some() {
                        terms.push(format!("{}*({h}.{branch}.e-{h}.n.e)", s.n(&field)));
                    }
                }
            }
            let trans = s.h("transformative");
            terms.push(format!(
                "{}*({}+0.5*{trans}.swirl_pyro)",
                s.n("shadowhunt_shell_count"),
                s.normal("E3")
            ));
            terms.push(format!("{}*{trans}.overload", s.n("electro_overload_rate")));
            terms.join("+")
        }
        "LaumaDefault" => s.branch("SkillHold2", "direct_moonbloom"),
        "NicoleDefault" => {
            let c = &input.character;
            let f = &c.params["Nicole"];
            let percent = |key| s.n(key) / 100.;
            let level = 100. + f64::from(c.level);
            let pen = percent("enemy_def_pen")
                + if co >= 6 && f["c6_def_ignore_active"] == true {
                    0.4
                } else {
                    0.
                };
            let defense = level
                / (level
                    + (100. + input.enemy_level())
                        * (1. - percent("enemy_def_minus"))
                        * (1. - pen));
            let shred = percent("enemy_res_minus")
                + if co >= 2 && f["c2_res_minus_active"] == true {
                    0.25
                } else {
                    0.
                };
            let res = crate::reaction::resistance(
                input.resistance(crate::timeline::Element::Pyro) - shred,
            );
            let crit = 1. + percent("field_crit").clamp(0., 1.) * percent("field_crit_dmg");
            let factor = (1. + percent("field_bonus")) * crit * defense * res;
            let arcane = if f["magus_arcane_active"] == true {
                3
            } else {
                0
            };
            let ratio = crate::skills::attack_ratio(c, "QSummon")?;
            format!(
                "({ratio}*({}+nicole_grant)+{arcane}*atk)*{factor}*min(recharge,{})",
                s.n("field_atk"),
                percent("recharge_demand")
            )
        }
        _ => return Err(Failure::unsupported("goal.name", name)),
    };
    Ok(s.finish(&value))
}

// Each entry counts the five attacks followed by the number that can
// aggravate. Thundering Fury changes the combo as well as the E count.
fn cyno(s: &mut Recipe<'_>) -> String {
    let co = s.input.character.constellation;
    let long = s.params["until_expire"] == true;
    let alt = s.params["combo"] == 1;
    let rounds = if long { 4. } else { 3. };
    let rate = s.n("aggravate_rate");
    let mut h = |t| s.with(t, json!({"under_judication":true}));
    let normals = ["QNormal1", "QNormal2", "QNormal3", "QNormal4", "QNormal5"].map(&mut h);
    let e = h("E2");
    let extra = h("E3");
    let quick = s.with("E2", json!({"under_judication":false}));
    let trans = s.h("transformative");
    let build = |fury| {
        let combo = match (co > 0, fury, alt, long) {
            (false, false, false, false) => [7., 3., 3., 6., 3., 9.],
            (false, false, false, true) => [6., 5., 5., 10., 4., 13.],
            (false, false, true, false) => [6., 6., 6., 6., 0., 9.],
            (false, false, true, true) => [9., 9., 8., 8., 0., 12.],
            (false, true, _, false) => [6., 6., 6., 0., 0., 6.99],
            (false, true, _, true) => [9., 9., 8., 0., 0., 9.],
            (true, false, false, false) => [6., 6., 6., 6., 3., 9.33],
            (true, false, false, true) => [9., 9., 8., 8., 4., 13.],
            (true, false, true, false) => [6., 6., 6., 12., 3., 12.],
            (true, false, true, true) => [8., 8., 8., 16., 4., 16.],
            (true, true, false, false) => [6., 6., 6., 6., 1.33, 10.33],
            (true, true, false, true) => [8., 8., 8., 8., 2., 13.],
            (true, true, true, false) => [6., 6., 6., 12., 0., 12.],
            (true, true, true, true) => [9., 9., 8., 16., 0., 16.],
        };
        let mut terms: Vec<_> = normals
            .iter()
            .zip(combo)
            .map(|(h, n)| format!("{h}.n.e*{n}"))
            .collect();
        let triggered = if fury { rounds } else { 0. };
        let c6 = if co == 6 { rounds } else { 0. };
        for (hit, base, count) in [
            (&normals[0], 0., combo[5]),
            (
                &quick,
                1. + triggered + if co == 0 { triggered } else { 0. },
                1. + triggered,
            ),
            (&e, rounds, rounds),
            (&extra, 3. * rounds + 4. * c6, rounds + 2. * c6),
        ] {
            terms.push(format!(
                "{base}*{hit}.n.e+{}*({hit}.aggravate.e-{hit}.n.e)",
                count * rate
            ));
        }
        terms.join("+")
    };
    format!("min(recharge,{})*(select(fury_four>0,{}, {})+{trans}.overload*{}+{trans}.electro_charged*{}+{trans}.hyperbloom*{})",
        s.n("recharge_requirement"),build(true),build(false),
        4.*rounds*s.n("overload_rate"),2.5*(rounds+1.)*s.n("elecharged_rate"),5.*rounds*s.n("hyperbloom_rate"))
}

fn dehya(s: &mut Recipe<'_>) -> String {
    let six = s.input.character.constellation == 6;
    let mut terms = Vec::new();
    for (skill, n) in [
        ("E1", 1.),
        ("E2", 1.),
        ("E3", s.n("e_count")),
        ("Q1", if six { 15. } else { 11. }),
        ("Q2", 1.),
    ] {
        let base = s.mix(skill, json!({"c2_rate":1,"c6_stack":0}));
        let total = if six && skill.starts_with('Q') {
            // Interpolate the expected CRIT damage gain from one C6 stack,
            // recomputing the expected stack count for each new circlet.
            let one = s.mix(skill, json!({"c2_rate":1,"c6_stack":1}));
            let terms: Vec<_> = (1..=16)
                .map(|i| format!("max(4,{i}*min(1,crit0+crit_attacking+crit_pyro+crit_burst))"))
                .collect();
            format!("({base}+({one}-{base})*68/({}))", terms.join("+"))
        } else {
            base
        };
        terms.push(format!("{n}*{total}"));
    }
    terms.join("+")
}
