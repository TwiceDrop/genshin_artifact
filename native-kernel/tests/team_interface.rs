use mona_native::execute_json;
use serde_json::{json, Value};

const SONG: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json");
const LUNAR: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-lunar-input.json");

#[test]
fn preview_separates_ordinary_talents_from_each_hit_modifier() {
    const SAKURA: &str =
        include_str!("../../docs/specs/native-rust-kernel/baseline/team-stellar-sakura-input.json");
    // Three distinct teammates have landed a hit in the preceding 20 s.
    // The second case has an enhanced totem, adding 80% ATK exactly once.
    for (source, name, time, base, adjusted) in [
        (SONG, "Skirk", 7.75, 2.8109, 2.8109 * 1.70),
        (SAKURA, "YaeMiko", 178. / 60., 1.7064, 1.7064 + 0.80),
    ] {
        let mut request: Value = serde_json::from_str(source).unwrap();
        request["operation"] = json!("team_preview");
        let preview = execute_json(&request.to_string()).unwrap();
        let role = preview["roles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["character"]["name"] == name)
            .unwrap();
        let hit = role["hits"]
            .as_array()
            .unwrap()
            .iter()
            .find(|h| (h["time"].as_f64().unwrap() - time).abs() < 1e-8)
            .unwrap();
        assert!((hit["base"]["atk"].as_f64().unwrap() - base).abs() < 1e-8);
        assert!((hit["effective"]["atk"].as_f64().unwrap() - adjusted).abs() < 1e-8);
        assert_eq!(hit["modifiers"].as_array().unwrap().len(), 1);
        assert!((hit["modifiers"][0]["value"].as_f64().unwrap() - (adjusted - base)).abs() < 1e-8);
    }
}

#[test]
fn weapon_trace_applies_proc_probability_once_and_shows_the_conditional_hit() {
    let mut request: Value = serde_json::from_str(SONG).unwrap();
    request["operation"] = json!("team_result");
    request["team"]["profiles"][0]["weapon"]["name"] = json!("FilletBlade");
    request["team"]["rotation"]["axis"]["timeline"] = json!([
        {"id":"n1","kind":"action","actor":"carry","action":"normal.1","timeMs":0},
        {"id":"n2","kind":"action","actor":"carry","action":"normal.2","timeMs":1000},
        {"id":"end","kind":"switch","actor":"healer","timeMs":1500}
    ]);
    let output = execute_json(&request.to_string()).unwrap();
    let hits = output["eventTrace"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["channel"] == "hits")
        .collect::<Vec<_>>();
    let weapon = hits
        .iter()
        .filter(|e| e["states"][0]["value"]["category"] == "equipment")
        .collect::<Vec<_>>();
    assert_eq!(weapon.len(), 2);
    // The second 50% attempt is live only when the first one failed.
    let full = 2401. * 2.4 * 190. / 390. * 0.9;
    for (row, chance) in weapon.into_iter().zip([0.5, 0.25]) {
        assert_eq!(row["probability"], chance);
        let state = &row["states"][0];
        assert_eq!(state["probability"], chance);
        assert_eq!(state["value"]["native"]["detail"]["final_multiplier"], 1.);
        assert!((state["value"]["non_critical"].as_f64().unwrap() - full).abs() < 1e-7);
    }
    let weighted = hits
        .iter()
        .map(|e| {
            let state = &e["states"][0];
            state["probability"].as_f64().unwrap() * state["value"]["expectation"].as_f64().unwrap()
        })
        .sum::<f64>();
    assert!((weighted - output["summary"]["damage"].as_f64().unwrap()).abs() < 1e-7);
}

#[test]
fn song_burst_preview_keeps_the_raw_hp_ratio_at_the_end_of_the_window() {
    let mut request: Value = serde_json::from_str(SONG).unwrap();
    request["operation"] = json!("team_preview");
    request["team"]["rotation"]["axis"]["timeline"] = json!([
        {"id":"song","kind":"action","actor":"support","action":"skill","timeMs":0},
        {"id":"during","kind":"action","actor":"support","action":"burst","timeMs":15999},
        {"id":"after","kind":"action","actor":"support","action":"burst","timeMs":16000},
    ]);
    let preview = execute_json(&request.to_string()).unwrap();
    let hits = preview["roles"][3]["hits"].as_array().unwrap();
    for (action, extra) in [("during", 0.864), ("after", 0.)] {
        let hit = hits.iter().find(|h| h["action"] == action).unwrap();
        let hp = 0.822182;
        assert!((hit["base"]["hp"].as_f64().unwrap() - hp).abs() < 1e-9);
        assert!((hit["effective"]["hp"].as_f64().unwrap() - hp * (1. + extra)).abs() < 1e-9);
        assert_eq!(
            hit["modifiers"].as_array().unwrap().len(),
            usize::from(extra > 0.)
        );
    }
}

#[test]
fn preview_shows_paws_and_preserves_an_inactive_constellation_choice() {
    let mut request: Value = serde_json::from_str(SONG).unwrap();
    request["operation"] = json!("team_preview");
    let team = &mut request["team"];
    team["profiles"][0]["character"]["name"] = json!("Diona");
    team["profiles"][0]["weapon"]["name"] = json!("HuntersBow");
    let r = &mut team["rotation"];
    r["characters"][0]["name"] = json!("Diona");
    r["axis"]["members"][0]["character"] = json!("Diona");
    r["axis"]["timeline"] = json!([
        {"id":"paws","kind":"action","actor":"carry","action":"skill.hold","timeMs":0,"when":{"constellationAtLeast":1}},
        {"id":"burst","kind":"action","actor":"carry","action":"burst","timeMs":1500},
        {"id":"end","kind":"switch","actor":"healer","timeMs":2500},
    ]);
    r["selections"] = json!([{"action":"paws","part":"claw/0","reactions":["Melt"]}]);
    let inactive = execute_json(&request.to_string()).unwrap();
    assert_eq!(inactive["casts"][0]["id"], "burst");
    request["team"]["rotation"]["characters"][0]["constellation"] = json!(1);
    request["team"]["profiles"][0]["character"]["constellation"] = json!(1);
    let active = execute_json(&request.to_string()).unwrap();
    assert_eq!(active["casts"][0]["frames"], 67);
    assert_eq!(active["casts"][0]["durationMs"], 1100);
    let hits = active["roles"][0]["hits"].as_array().unwrap();
    assert_eq!(hits.iter().filter(|h| h["action"] == "paws").count(), 5);
    assert!((hits[0]["base"]["atk"].as_f64().unwrap() - 0.7546).abs() < 1e-8);
    request["team"]["rotation"]["axis"]["timeline"][0]["when"]["constellationAtLeast"] = json!(2);
    request["team"]["rotation"]["selections"][0]["part"] = json!("claw/5");
    assert!(execute_json(&request.to_string())
        .unwrap_err()
        .reason
        .contains("claw/5"));
}

#[test]
fn expectation_preserves_both_healing_outcomes_with_empty_artifact_slots() {
    let mut request: Value = serde_json::from_str(SONG).unwrap();
    request["operation"] = json!("team_expectation");
    let team = &mut request["team"];
    team["initial_hp"] = json!([0.35, 0.25, 0.3, 0.45]);
    for profile in team["profiles"].as_array_mut().unwrap() {
        profile["artifacts"] = json!([]);
    }
    team["rotation"]["characters"][2]["constellation"] = json!(4);
    team["profiles"][2]["character"]["constellation"] = json!(4);
    team["rotation"]["axis"]["timeline"] = json!([
        {"id":"burst","kind":"action","actor":"healer","action":"burst","timeMs":0},
        {"id":"end","kind":"switch","actor":"carry","timeMs":1500}
    ]);
    let result = execute_json(&request.to_string()).unwrap();
    assert_eq!(result["cancelled"], false);
    let paths = result["paths"].as_array().unwrap();
    assert_eq!(paths.len(), 2);
    let raw = |index: usize| paths[index]["report"]["heals"][1]["raw"].as_f64().unwrap();
    assert_eq!(raw(1), 2. * raw(0));
    let mut expected = 0.;
    // Base 5% plus Escoffier's 19.2% ascension bonus.
    for (path, weight) in paths.iter().zip([0.758, 0.242]) {
        assert!((path["weight"].as_f64().unwrap() - weight).abs() < 1e-12);
        assert_eq!(path["report"]["rolls"].as_array().unwrap().len(), 1);
        expected += weight * path["report"]["damage"].as_f64().unwrap();
    }
    assert!((result["summary"]["damage"].as_f64().unwrap() - expected).abs() < 1e-7);
    assert_eq!(result["summary"]["branches"], 2);
    request["operation"] = json!("team_result");
    let view = execute_json(&request.to_string()).unwrap();
    assert_eq!(view["summary"], result["summary"]);
    let events = view["eventTrace"]["events"].as_array().unwrap();
    let burst = events.iter().find(|e| e["channel"] == "hits").unwrap();
    assert_eq!(burst["states"].as_array().unwrap().len(), 1);
    assert_eq!(burst["probability"], 1.);
    let heal = events
        .iter()
        .find(|e| e["channel"] == "heals" && e["states"][0]["value"]["label"] == "escoffier.tick")
        .unwrap();
    assert_eq!(heal["states"].as_array().unwrap().len(), 2);
    assert_eq!(heal["states"][0]["value"]["raw"], raw(0));
    assert_eq!(heal["states"][1]["value"]["raw"], raw(1));
}

#[test]
fn single_target_score_keeps_the_same_all_target_resource_consumption() {
    let mut request: Value = serde_json::from_str(LUNAR).unwrap();
    request["team"]["rotation"]["freezable"] = json!([true, true]);
    request["team"]["initial_hp"] = json!([0.6, 0.9, 0.25, 0.4]);
    request["team"]["damage_scope"] = json!("all");
    let all = execute_json(&request.to_string()).unwrap();
    request["team"]["damage_scope"] = json!("single");
    let one = execute_json(&request.to_string()).unwrap();
    assert_eq!(
        all["hits"][0]["health"]["ratios"],
        request["team"]["initial_hp"]
    );
    assert_eq!(all["resources"], one["resources"]);
    let rows = all["hits"].as_array().unwrap();
    assert!(rows.iter().any(|h| h["target"] == 1));
    let first = rows.iter().filter(|h| h["target"] == 0).collect::<Vec<_>>();
    assert_eq!(json!(first), one["hits"]);
    assert!(first
        .iter()
        .any(|h| h["model"] == "reaction.lunarCrystallize"));
    assert!(one["damage"].as_f64().unwrap() < all["damage"].as_f64().unwrap());
}

#[test]
fn rotation_choices_follow_the_resolved_element() {
    let input: Value = serde_json::from_str(LUNAR).unwrap();
    let result = execute_json(
        &json!({"operation":"rotation","rotation":input["team"]["rotation"]}).to_string(),
    )
    .unwrap();
    let rows = result["segments"].as_array().unwrap();
    let geo = rows.iter().find(|s| s["element"] == "Geo").unwrap();
    let water = rows.iter().find(|s| s["element"] == "Hydro").unwrap();
    assert_eq!(
        geo["options"],
        json!([{"Crystallize":"Pyro"},{"Crystallize":"Hydro"},{"Crystallize":"Cryo"},{"Crystallize":"Electro"}])
    );
    assert_eq!(water["options"], json!(["Vaporize", "ElectroCharged"]));
}
