use mona_native::{
    catalog::character,
    rotation::catalog,
    team::{evaluate, Team},
    timeline::{ManualReaction, Selection},
};
use serde_json::{json, Value};

fn input(names: [&str; 4], cons: u8, actions: &[(usize, &str, u64)]) -> Team {
    let template: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json"
    ))
    .unwrap();
    let mut team: Team = serde_json::from_value(template["team"].clone()).unwrap();
    let axis = &mut team.rotation.axis;
    for (i, member) in axis.members.iter_mut().enumerate() {
        member.character = names[i].to_owned();
        member.slot = format!("slot{i}");
        let profile = &mut team.profiles[i];
        let c = &mut profile.character;
        c.name = member.character.clone();
        c.constellation = cons;
        c.skill1 = 9;
        c.skill2 = 9;
        c.skill3 = 9;
        let row = character(&c.name, c.level, c.ascend).unwrap();
        profile.weapon.name = match row.weapon.as_str() {
            "Sword" => "DullBlade",
            "Claymore" => "WasterGreatsword",
            "Polearm" => "BeginnersProtector",
            "Catalyst" => "ApprenticesNotes",
            "Bow" => "HuntersBow",
            kind => panic!("{kind}"),
        }
        .into();
        team.rotation.characters[i] = c.clone();
    }
    axis.initial_active_slot = "slot0".into();
    axis.timeline = actions
        .iter()
        .enumerate()
        .map(|(i, &(owner, id, ms))| {
            let mut command =
                json!({"actor":format!("slot{owner}"),"id":format!("c{i}"),"timeMs":ms});
            if id == "switch" {
                command["kind"] = json!("switch");
            } else {
                command["kind"] = json!("action");
                command["action"] = json!(id);
            }
            serde_json::from_value(command).unwrap()
        })
        .collect();
    team
}

#[test]
fn every_registered_command_binds_to_the_actual_team_damage_backend() {
    let mut attempts = 0;
    let mut errors = Vec::new();
    for (name, package) in catalog() {
        let mut names = [name.as_str(), "Mona", "Diona", "YaeMiko"];
        if let Some(i) = names[1..].iter().position(|other| other == name) {
            names[i + 1] = "Qiqi";
        }
        for action in package.actions.keys() {
            for co in [0, 6] {
                attempts += 1;
                let team = input(names, co, &[(0, action, 0), (1, "switch", 15000)]);
                match evaluate(&team, &[]) {
                    Ok(report) => assert!(
                        report.damage.is_finite()
                            && report.contributions.iter().all(|x| x.is_finite())
                    ),
                    Err(e) => errors.push(format!("{name}/{action} C{co} {e:?}")),
                }
            }
        }
    }
    assert!(
        errors.is_empty(),
        "{} failures\n{}",
        errors.len(),
        errors.join("\n")
    );
    assert_eq!(attempts, 524);
}

#[test]
fn manual_selections_modify_only_the_chosen_segment_and_its_following_window() {
    let mut team = input(
        ["Diona", "Mona", "Qiqi", "YaeMiko"],
        0,
        &[
            (0, "skill", 0),
            (0, "normal.1", 1500),
            (1, "skill", 2000),
            (0, "switch", 2500),
        ],
    );
    let original = evaluate(&team, &[]).unwrap();
    team.rotation.selections = vec![
        Selection {
            action: "c0".into(),
            part: "claw/0".into(),
            reactions: vec![ManualReaction::Melt, ManualReaction::Superconduct],
        },
        Selection {
            action: "c2".into(),
            part: "phantom/0".into(),
            reactions: vec![ManualReaction::Vaporize, ManualReaction::ElectroCharged],
        },
    ];
    let selected = evaluate(&team, &[]).unwrap();
    // Five artifacts with 20 mastery each give 1 + 25*100/(9*1500).
    let em = 1. + 2500. / 13500.;
    assert_eq!(selected.manual_events.len(), 4);
    // One superconduct notification calls Diona's real follow-up at +10,
    // +11 and +12 frames. It does not add a superconduct damage row.
    let follow = selected
        .hits
        .iter()
        .filter(|h| h.index == Some(15))
        .map(|h| (h.role, h.at.time.ticks()))
        .collect::<Vec<_>>();
    assert_eq!(follow, [(0, 2550), (0, 2600), (0, 2650)]);
    assert_eq!(selected.hits.len(), original.hits.len() + 3);
    for a in &original.hits {
        let b = selected
            .hits
            .iter()
            .find(|b| b.event_id == a.event_id)
            .unwrap();
        let expected = match b.part.as_str() {
            "claw/0" => 1.5 * em,
            "normal.1" => 1.15 / 0.9,
            "phantom/0" => {
                assert_eq!((b.role, b.active), (1, 0));
                assert_eq!(b.snapshot.unwrap().time.ticks(), 6000);
                2. * em
            }
            _ => 1.,
        };
        assert!(
            (b.damage.non_critical / a.damage.non_critical - expected).abs() < 1e-10,
            "{b:?}"
        );
    }
}

#[test]
fn diona_c2_adds_one_skill_bonus_to_five_paws() {
    let cast = |constellation| {
        let mut team = input(
            ["Diona", "Mona", "Qiqi", "YaeMiko"],
            0,
            &[(0, "skill.hold", 0), (1, "switch", 3000)],
        );
        team.rotation.characters[0].constellation = constellation;
        team.profiles[0].character.constellation = constellation;
        evaluate(&team, &[]).unwrap().hits
    };
    let one = cast(1);
    let two = cast(2);
    assert_eq!((one.len(), two.len()), (5, 5));
    for (j, (a, b)) in one.iter().zip(two).enumerate() {
        assert_eq!(b.at.time.ticks(), (41 + j as u64) * 50);
        assert_eq!(b.index, Some(10));
        assert_eq!(b.category, "skill");
        assert_eq!((b.active, b.role, b.target), (0, 0, 0));
        // At level 90 the existing 24% Cryo bonus shares this multiplier.
        assert!((b.damage.non_critical / a.damage.non_critical - 1.39 / 1.24).abs() < 1e-12);
    }
}

#[test]
fn sibling_travelers_use_the_same_frostglow_and_elemental_infusion() {
    let play = |name| {
        let team = input(
            [name, "Danica", "Diona", "Anastasya"],
            6,
            &[
                (1, "skill", 0),
                (0, "skill", 1000),
                (0, "normal.1", 1800),
                (0, "burst", 2800),
                (0, "switch", 5000),
            ],
        );
        let report = evaluate(&team, &[]).unwrap();
        assert_eq!(
            report
                .hits
                .iter()
                .filter(|h| h.role == 0 && h.index == Some(13))
                .count(),
            3
        );
        report.damage
    };
    assert_eq!(play("AetherCryo"), play("LumineCryo"));
}
