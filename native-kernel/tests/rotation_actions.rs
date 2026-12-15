use mona_native::rotation::{Axis, Character, Rotation};
use mona_native::timeline::{Element, Time};
use serde_json::json;

fn scenario(names: [&str; 4], constellation: u8, actions: &[(usize, &str, u64)]) -> Rotation {
    let members: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, name)| json!({"character":name,"slot":format!("member{i}")}))
        .collect();
    let timeline:Vec<_>=actions.iter().enumerate().map(|(i,(role,id,ms))|{
        let mut row=json!({"id":format!("a{i}"),"kind":"action","actor":format!("member{role}"),"timeMs":ms,"action":id});
        if *id=="switch"{row["kind"]=json!("switch");row.as_object_mut().unwrap().remove("action");}
        row
    }).collect();
    let axis: Axis = serde_json::from_value(json!({"format":"mona-action-axis","formatVersion":1,
        "id":"synthetic","title":"action coverage","members":members,
        "initialActiveSlot":"member0","endHit":"include","timeline":timeline}))
    .unwrap();
    Rotation {
        characters: names.map(|name| Character {
            name: name.into(),
            level: 90,
            ascend: false,
            constellation,
            skill1: 9,
            skill2: 9,
            skill3: 9,
            params: json!({}),
            resonated_elements: vec![],
        }),
        axis,
        freezable: vec![true],
        blizzard_strayer: [false; 4],
        selections: vec![],
    }
}

#[test]
fn sucrose_burst_keeps_first_absorption_and_cast_snapshot() {
    for (c, count) in [(0, 3), (2, 4)] {
        let axis = scenario(
            ["Sucrose", "Mona", "YaeMiko", "Qiqi"],
            c,
            &[
                (0, "burst", 0),
                (1, "normal.1", 1000),
                (2, "normal.1", 2000),
                (3, "switch", 9000),
            ],
        );
        let plan = axis.compile().unwrap();
        let hits: Vec<_> = plan.segments.iter().filter(|s| s.role == 0).collect();
        assert_eq!(hits.len(), count * 2);
        for (i, pair) in hits.chunks_exact(2).enumerate() {
            assert_eq!(pair[0].element, Element::Anemo);
            assert_eq!(pair[1].element, Element::Hydro);
            assert_eq!(pair[0].at.time, Time::frames(137 + i as u64 * 120));
            assert_eq!(pair[0].snapshot, pair[1].snapshot);
            assert_eq!(pair[0].snapshot.unwrap().time, Time::frames(47));
        }
        assert!(plan.covered("sucrose.absorbed/Hydro", hits[0].at));
        assert!(plan.covered("sucrose.a4", hits[2].at));
    }
}

#[test]
fn faruzan_empowered_arrow_accounts_for_travel_and_finite_collapse() {
    let mut axis = scenario(
        ["Faruzan", "Mona", "Qiqi", "Vesna"],
        0,
        &[(0, "skill", 0), (0, "charged", 1000)],
    );
    axis.axis.timeline[1].params = Some([("travelMs".into(), 750.)].into());
    let plan = axis.compile().unwrap();
    assert_eq!(plan.end, Time::ms(1750) + Time::frames(49 + 33));
    let collapse = plan.segments.iter().find(|s| s.index == 10).unwrap();
    assert_eq!(collapse.at.time, plan.end);
    assert_eq!(
        collapse.snapshot.unwrap().time,
        Time::ms(1750) + Time::frames(49)
    );
}

#[test]
fn each_cryo_traveler_can_infuse_and_coordinate_after_conduct() {
    for traveler in ["AetherCryo", "LumineCryo"] {
        let axis = scenario(
            [traveler, "Danica", "Diona", "Anastasya"],
            6,
            &[
                (1, "skill", 0),
                (0, "skill", 1000),
                (0, "normal.1", 1800),
                (0, "burst", 2800),
                (0, "switch", 5000),
            ],
        );
        let plan = axis.compile().unwrap();
        let normal = plan
            .segments
            .iter()
            .find(|s| s.role == 0 && s.index == 0)
            .unwrap();
        assert_eq!(normal.element, Element::Cryo);
        assert_eq!(normal.config[traveler]["e_infusion"], true);
        assert!(plan
            .segments
            .iter()
            .any(|s| s.role == 0 && s.index == 11 && s.at.time == normal.at.time));
        let javelin: Vec<_> = plan
            .segments
            .iter()
            .filter(|s| s.role == 0 && s.index == 13)
            .collect();
        assert_eq!(javelin.len(), 3);
        assert_eq!(javelin[0].params[traveler]["cold_glow_stacks"], 1);
    }
}

#[test]
fn every_registered_command_compiles_against_both_constellation_extremes() {
    let catalog = mona_native::rotation::catalog();
    assert_eq!(catalog.len(), 24);
    let mut count = 0;
    for (name, package) in catalog {
        for action in package.actions.keys() {
            count += 1;
            let mut names = [name.as_str(), "Mona", "Diona", "YaeMiko"];
            if let Some(i) = names[1..].iter().position(|&other| other == name) {
                names[i + 1] = "Qiqi";
            }
            for c in [0, 6] {
                let rotation = scenario(names, c, &[(0, action, 0), (1, "switch", 15000)]);
                let compiled = rotation
                    .compile()
                    .unwrap_or_else(|reason| panic!("{name}.{action} C{c}: {reason}"));
                assert!(compiled.replay.events.iter().any(|e|matches!(&e.kind,mona_native::timeline::EventKind::Command{name} if name==action)));
                for event in compiled
                    .replay
                    .events
                    .iter()
                    .filter(|e| e.is_character_hit())
                {
                    let s = compiled
                        .segment(event)
                        .unwrap_or_else(|| panic!("{name}.{action} C{c}: {}", event.id));
                    assert_eq!(event.hit_element(), Some(s.element));
                }
            }
        }
    }
    assert_eq!(count, 262);
}
