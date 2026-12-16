use kuutar_core::execute_json;
use serde_json::{json, Value};

const LUNAR: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-lunar-input.json");
const FREEZE: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json");

fn result(mut request: Value) -> Value {
    request["operation"] = json!("team_result");
    let view = execute_json(&request.to_string()).unwrap();
    request["operation"] = json!("team_expectation");
    let reference = execute_json(&request.to_string()).unwrap();
    assert_eq!(view["summary"], reference["summary"]);
    view
}

fn rows<'a>(view: &'a Value, channel: &'a str) -> impl Iterator<Item = &'a Value> {
    view["eventTrace"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(move |e| e["channel"] == channel)
        .map(|e| &e["states"][0]["value"])
}

#[test]
fn team_trace_keeps_each_application_separate_from_manual_and_automatic_reactions() {
    let mut request: Value = serde_json::from_str(LUNAR).unwrap();
    request["team"]["rotation"]["freezable"] = json!([true, true]);
    request["team"]["damage_scope"] = json!("single");
    request["team"]["rotation"]["selections"] = json!([{
        "action":"linnea-refresh","part":"pummeler/0/0","reactions":[{"Crystallize":"Hydro"},{"Crystallize":"Pyro"}]
    }]);
    let view = result(request);
    let contact = |v: &&Value| v["action"] == "linnea-refresh" && v["segment"] == "pummeler/0/0";
    let hits: Vec<_> = rows(&view, "hits").filter(contact).collect();
    assert_eq!(hits.len(), 1);
    let h = hits[0];
    assert_eq!(h["phase"], "hit");
    assert_eq!(h["time"], 3.);
    assert_eq!(h["target"], 0);
    assert_eq!(h["part"], 1);
    let applications: Vec<_> = rows(&view, "applications").filter(contact).collect();
    // The second target is still resolved for reactions and resource use.
    assert_eq!(applications.len(), 2);
    for (i, a) in applications.iter().enumerate() {
        assert_eq!(a["phase"], "application");
        assert_eq!(a["targets"], json!([i]));
        assert_eq!(a["parentId"], h["eventId"]);
        assert_eq!(
            a["at"]["step"].as_u64().unwrap(),
            h["at"]["step"].as_u64().unwrap() + 1
        );
        assert_eq!(a["element"], "Geo");
        assert_eq!(a["gauge"], 1.);
        assert_eq!(a["accepted"], true);
        assert_eq!(a["part"], 1);
        assert_eq!(a["role"], 2);
        assert!(a.get("expectation").is_none());
    }
    let rejected: Vec<_> = rows(&view, "applications")
        .filter(|a| a["action"] == "linnea-refresh" && a["segment"] == "pummeler/0/1")
        .collect();
    assert_eq!(rejected.len(), 2);
    for a in rejected {
        assert_eq!(a["time"], 3.3);
        assert_eq!(a["part"], 2);
        assert_eq!(a["accepted"], false);
        assert_eq!(a["source"]["Application"]["result"]["attached"], false);
    }
    let reactions: Vec<_> = rows(&view, "effects")
        .filter(contact)
        .filter(|e| e["targets"] == json!([0]))
        .collect();
    assert_eq!(reactions.len(), 2);
    assert_eq!(reactions[0]["label"], "月结晶");
    assert_eq!(
        reactions[0]["priority"][0]["selected"],
        json!({"Crystallize":"Hydro"})
    );
    assert_eq!(reactions[1]["reaction"], json!({"Crystallize":"Pyro"}));
    for e in &reactions {
        assert_eq!(e["phase"], "reaction");
        assert_eq!(e["parentId"], h["eventId"]);
        assert_eq!(e["trigger"], 2);
        assert_eq!(e["active"], 2);
    }
    assert_eq!(
        h["reactions"],
        json!([reactions[0]["eventId"], reactions[1]["eventId"]])
    );
}

#[test]
fn team_trace_delayed_damage_tracks_contributor_trigger_and_current_active_separately() {
    let view = result(serde_json::from_str(LUNAR).unwrap());
    assert!((view["summary"]["damage"].as_f64().unwrap() - 467560.46777315927).abs() < 1e-6);
    assert_eq!(rows(&view, "hits").count(), 102);
    let harmony = rows(&view, "effects")
        .find(|e| {
            e["label"] == "月笼谐奏"
                && e["action"] == "linnea-refresh"
                && e["segment"] == "pummeler/1/0"
        })
        .unwrap();
    assert_eq!(harmony["time"], 5.5);
    assert_eq!(harmony["trigger"], 2);
    assert_eq!(harmony["active"], 3);
    assert_eq!(harmony["part"], 3);
    let hits: Vec<_> = rows(&view, "hits")
        .filter(|h| h["reactionId"] == harmony["eventId"])
        .collect();
    // Three participants share each of three projectiles. The second
    // projectile lands after the swap to slot 0, with the original trigger.
    assert_eq!(hits.len(), 9);
    for (part, (frames, active)) in [(23, 3), (35, 0), (47, 0)].into_iter().enumerate() {
        let contributions: Vec<_> = hits.iter().filter(|h| h["part"] == part).collect();
        assert_eq!(contributions.len(), 3);
        for role in [1, 2, 3] {
            let h = contributions.iter().find(|h| h["role"] == role).unwrap();
            assert_eq!(h["phase"], "reaction_damage");
            assert_eq!(h["trigger"], 2);
            assert_eq!(h["active"], active);
            assert_eq!(h["onField"], role == active);
            assert_eq!(h["eventId"], contributions[0]["eventId"]);
            assert!((h["time"].as_f64().unwrap() - 5.5 - frames as f64 / 60.).abs() < 1e-9);
            assert!(h["native"].get("eventTrace").is_none());
        }
    }
    let sum = rows(&view, "hits")
        .map(|h| h["expectation"].as_f64().unwrap())
        .sum::<f64>();
    assert!((sum - 467560.46777315927).abs() < 1e-6);
}

#[test]
fn team_trace_freeze_points_to_the_application_and_back_to_the_originating_hit() {
    let view = result(serde_json::from_str(FREEZE).unwrap());
    let freeze = rows(&view, "effects")
        .find(|e| e["label"] == "冻结")
        .unwrap();
    let app = rows(&view, "applications")
        .find(|a| a["eventId"] == freeze["parentId"])
        .unwrap();
    let hit = rows(&view, "hits")
        .find(|h| h["eventId"] == app["parentId"])
        .unwrap();
    assert_eq!(freeze["trigger"], 2);
    assert_eq!(app["accepted"], true);
    assert_eq!(app["source"]["Application"]["result"]["froze"], true);
    assert_eq!(hit["role"], 2);
    assert_eq!(hit["trigger"], 2);
    assert_eq!(hit["reactions"], json!([freeze["eventId"]]));
}
