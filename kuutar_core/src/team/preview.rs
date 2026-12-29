//! Editor preview from resolved skills. The same binding as team scoring
//! supplies talent ratios. Gear and HP-consumption amplification stay out.
use super::{Bound, Kind, Plan, Team};
use crate::{
    input::Skill,
    rotation::{catalog, Compiled},
    special::{ImpactKind, SpecialKind},
    timeline::{Event, EventKind},
    Result,
};
use serde_json::{json, Value};

fn ratios(v: [f64; 4]) -> Value {
    json!({"atk":v[0],"hp":v[1],"def":v[2],"em":v[3]})
}

fn talent(hit: &Bound) -> (&'static str, [f64; 4]) {
    match hit {
        Bound::Catalog(h) => (h.name, h.team_ratios()),
        Bound::Specific(h) => (h.name, h.team_ratios()),
    }
}

fn casts(team: &Team, c: &Compiled) -> Vec<Value> {
    let roots: Vec<_> = c
        .replay
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Command { name } => Some((e, name.as_str())),
            EventKind::Switch => Some((e, "switch")),
            _ => None,
        })
        .collect();
    let mut output = Vec::new();
    let mut pneuma = false;
    for (i, &(e, id)) in roots.iter().enumerate() {
        if id == "switch" {
            continue;
        }
        let actor = &team.rotation.characters[e.role];
        let name = actor.name.as_str();
        let next = roots
            .get(i + 1)
            .filter(|(n, key)| n.role == e.role && *key != "switch")
            .map(|(_, k)| *k);
        if name == "Furina" && id == "charged" {
            pneuma = !pneuma;
        }
        let Some(initial) = catalog()[name].actions[id].frames else {
            continue;
        };
        let frames = match (name, id, next) {
            ("Diona", "skill.hold", Some("burst")) => 67,
            ("Diona", "burst", Some("skill" | "skill.hold")) => 64,
            ("AetherCryo" | "LumineCryo", "skill", Some("burst")) => 33,
            ("AetherCryo" | "LumineCryo", "burst", Some(_)) => 75,
            ("AetherCryo" | "LumineCryo", "charged", Some("burst")) => 36,
            ("AetherCryo" | "LumineCryo", "charged", Some("skill")) => 37,
            ("Furina", "skill", _) if pneuma => 57,
            ("Odette", "skill", _)
                if c.segments
                    .iter()
                    .any(|s| s.action == e.action && s.part == "coda/0") =>
            {
                76
            }
            ("Faruzan", "charged", _)
                if actor.talent1()
                    && c.resources.iter().any(|r| {
                        r.action == e.action && r.resource == "faruzan.arrows" && r.after < r.before
                    }) =>
            {
                60
            }
            ("Skirk", _, _) if c.covered("skirkPhase", e.at) => match id {
                "burst" => 41,
                "charged" => 54,
                "normal.1" => 30,
                "normal.2" => 43,
                "normal.3" => 42,
                "normal.4" => 60,
                _ => initial,
            },
            _ => initial,
        };
        output.push(json!({"id":e.action,"frames":frames,"durationMs":((frames+3)/6)*100}));
    }
    output
}

fn extra(e: &Event) -> (&'static str, &'static str) {
    let EventKind::Special(SpecialKind::Hit(hit)) = &e.kind else {
        unreachable!()
    };
    match hit.kind {
        ImpactKind::Harmony => ("月笼谐奏", "reaction.lunarCrystallize"),
        ImpactKind::Wind => ("星扩散·风伤", "reaction.stellarSwirl"),
        ImpactKind::Vortex => ("星涡爆发", "reaction.stellarSwirl"),
    }
}

pub(super) fn evaluate(team: &Team) -> Result<Value> {
    let plan = Plan::prepare(team, &[], super::PlanMode::Preview)?;
    let c = &plan.compiled;
    let mut base = [[0.; 4]; 4];
    let mut effective = base;
    let mut hits: [Vec<Value>; 4] = std::array::from_fn(|_| Vec::new());
    for contact in &plan.contacts {
        let e = &c.replay.events[contact.event];
        let role = e.role;
        let mut modifiers = Vec::new();
        let (label, model, raw, adjusted) = match &contact.kind {
            Kind::Character { segment, bound } => {
                let s = &c.segments[*segment];
                let (label, mut raw) = talent(&bound[0]);
                let mut adjusted = raw;
                let owner = team.rotation.characters[role].name.as_str();
                if owner == "Vodyanitsa" && s.index == 11 && c.covered("vodySong", s.at) {
                    // The bound HP ratio includes the song. Read the same
                    // skill with the segment's pre-song parameters for the
                    // separate base column in this editor-only projection.
                    let mut profile = team.profiles[role].clone();
                    profile.character.params = s.params.clone();
                    let skill = Skill {
                        index: s.index,
                        config: s.config.clone(),
                    };
                    let plain = Bound::bind(&profile, &skill, "normal")?;
                    raw[1] = talent(&plain).1[1] * s.talent_share;
                    modifiers.push(
                        json!({"label":"遥久之歌·独立倍率","stat":"hp","value":adjusted[1]-raw[1]}),
                    );
                }
                if owner == "Skirk" {
                    let extra = plan.skirk_bonus(s) * raw[0];
                    if extra != 0. {
                        adjusted[0] += extra;
                        modifiers
                            .push(json!({"label":"丝柯克·万流归寂","stat":"atk","value":extra}));
                    }
                }
                if let Some(extra) = super::stellar::yae_bonus(s) {
                    adjusted[0] += extra;
                    modifiers
                        .push(json!({"label":"八重神子·祓所之讬宣","stat":"atk","value":extra}));
                }
                let hp = s.state["hpRatioBonus"].as_f64().unwrap_or(0.) * s.talent_share;
                raw[1] -= hp;
                if hp != 0. {
                    modifiers.push(json!({"label":"芙宁娜·六命始基力追加","stat":"hp","value":hp}));
                }
                let stellar = match (s.model.as_deref(), e.special_before) {
                    (Some("direct.stellarConduct" | "reaction.stellarConduct"), Some(st)) => {
                        Some(st.coefficient)
                    }
                    (Some("direct.stellarSwirl"), Some(st)) => Some(st.swirl_coefficient),
                    _ => None,
                };
                if let Some(factor) = stellar {
                    let (stat, index) = if s.state["stellarScaling"] == "em" {
                        ("em", 3)
                    } else {
                        ("atk", 0)
                    };
                    adjusted[index] *=
                        factor * s.state["stellarIndependent"].as_f64().unwrap_or(1.);
                    if adjusted[index] != raw[index] {
                        modifiers.push(json!({"label":"极星辉域","stat":stat,"value":adjusted[index]-raw[index]}));
                    }
                }
                (label, s.model.as_deref(), raw, adjusted)
            }
            Kind::Special => {
                let (label, model) = extra(e);
                (label, Some(model), [0.; 4], [0.; 4])
            }
        };
        for k in 0..4 {
            base[role][k] += raw[k];
            effective[role][k] += adjusted[k];
        }
        hits[role].push(json!({
            "time":e.at.time.seconds(),"label":label,"element":e.hit_element(),
            "onField":e.active==role,"eventId":e.id,"action":e.action,"part":e.part,
            "base":ratios(raw),"effective":ratios(adjusted),"modifiers":modifiers,"damageModel":model
        }));
    }
    let roles:Vec<_>=hits.iter().enumerate().map(|(i,h)|{
        let mut character=team.rotation.characters[i].clone();
        character.skill2=team.rotation.team_skill2(i,&plan.elements);
        json!({"character":{"name":character.name,"level":character.level,"constellation":character.constellation,
                "skill1":character.skill1,"skill2":character.skill2,"skill3":character.skill3},
                "hits":h,"base":ratios(base[i]),"effective":ratios(effective[i])})
    }).collect();
    let windows:Vec<_>=c.windows.iter().filter(|w|w.end > w.start.time).map(|w|{
        json!({"key":w.key,"role":w.role,"start":w.start.time.seconds(),"end":w.end.seconds()})
    }).collect();
    Ok(
        json!({"duration":c.end.seconds(),"endHit":team.rotation.axis.end_hit,
        "windows":windows,"casts":casts(team,c),"roles":roles}),
    )
}
