use kuutar_core::team::{evaluate, Team};
use serde_json::Value;

fn input(raw: &str, expected: &Value) -> Team {
    let source: Value = serde_json::from_str(raw).unwrap();
    let mut team: Team = serde_json::from_value(source["team"].clone()).unwrap();
    team.rotation.characters = serde_json::from_value(expected["characters"].clone()).unwrap();
    for (role, p) in team.profiles.iter_mut().enumerate() {
        p.character = team.rotation.characters[role].clone();
    }
    team
}
fn close(key: &str, got: f64, want: f64) {
    assert!(
        (got - want).abs() <= 1e-6_f64.max(want.abs() * 1e-9),
        "{key} got {got}, expected {want}"
    );
}

// The old ordinary Hydro swirl both dealt damage and consumed the aura.
// With no manual choices it does neither. Keep the captured evidence intact
// and forecast the changed stellar contacts using old hits from the same
// buff window, element, party members, and vortex state.
fn retained_water(id: &str, co: u8, rows: &mut Vec<Value>) {
    let (ordinary, added, moved): (&[u64], &[(u64, u64)], &[(u64, u64)]) = match (id, co) {
        ("swirl", 6) => (
            &[39950],
            &[(46350, 46800), (46350, 46800), (51150, 52650)],
            &[(54200, 49800)],
        ),
        ("vortex", 0) => (&[42650, 44150], &[(54450, 55650)], &[(58250, 57000)]),
        ("vortex", 6) => (&[51200], &[(44250, 55650)], &[]),
        _ => return,
    };
    for &at in ordinary {
        let i = rows
            .iter()
            .position(|r| r[0] == at && r[2].is_null() && r[3] == r[4] && r[4] == r[5])
            .unwrap();
        rows.remove(i);
    }
    for &(from, to) in added {
        let wave: Vec<_> = rows
            .iter()
            .filter(|r| r[0] == from && r[2].is_null())
            .cloned()
            .collect();
        assert!(!wave.is_empty());
        for mut member in wave {
            member[0] = to.into();
            rows.push(member);
        }
    }
    for &(from, to) in moved {
        for row in rows.iter_mut().filter(|r| r[0] == from && r[2].is_null()) {
            row[0] = to.into();
        }
    }
    if id == "vortex" && co == 6 {
        let c4 = rows
            .iter_mut()
            .find(|r| r[0] == 57200 && r[1] == 2 && r[2] == 25)
            .unwrap();
        c4[0] = (55500 + 50 * (3 + 5)).into();
    }
}

// The captured C6 run counted Danica's share as a fourth Cryo share.
// Only the Queen's hits from Glory Q onward have all four shares here.
fn mixed_honors(rows: &mut [Value], donor: f64) {
    let atk = |n: f64| 541. * (1. + 3. * 0.466 + n * 0.195) + 311. + donor * 0.236;
    let atk_ratio = atk(3.) / atk(4.);
    for row in rows {
        let time = row[0].as_u64().unwrap();
        if time < 31200 || row[1] != 0 {
            continue;
        }
        let ratio = match row[2].as_u64().unwrap() {
            19..=23 | 27 | 29..=31 => {
                // Diona's 200 EM and 40% expire before Judgment III.
                let (em, bonus) = if time < 51300 {
                    (300., 0.4)
                } else {
                    (100., 0.)
                };
                let factor = |x: f64| 1. + bonus + donor * 0.0001 + 6. * x / (2000. + x);
                let body_ratio = atk_ratio * factor(em + 78.) / factor(em);
                // Ode is flat damage, after EM and before elevation and resistance.
                let flat = donor * 0.8 * 1.4 * 1.1;
                1. + (body_ratio - 1.) * (1. - flat / row[4].as_f64().unwrap())
            }
            15 | 17 | 18 | 28 => atk_ratio,
            index => panic!("unexpected Glory hit {index}"),
        };
        for j in 3..=5 {
            row[j] = (row[j].as_f64().unwrap() * ratio).into();
        }
    }
}

fn compare(id: &str, request: &str, scores: &str) {
    let scores: Value = serde_json::from_str(scores).unwrap();
    for co in [0, 6] {
        let want = &scores[co.to_string()];
        let team = input(request, want);
        let result = evaluate(&team, &[]).unwrap();
        let mut correction = 0.;
        let mut corrected = 0;
        let mut rows = want["hits"].as_array().unwrap().clone();
        retained_water(id, co, &mut rows);
        if id == "cryo" {
            let guard = &want["singleGuard"];
            close(
                "guard ATK",
                guard["guard"].as_f64().unwrap(),
                (337. + 185.) * 0.2,
            );
            close("donor ATK", guard["donor"].as_f64().unwrap(), 1817.492);
            for correction in guard["adjusted"].as_array().unwrap() {
                let i = correction[0].as_u64().unwrap() as usize;
                for j in 0..3 {
                    rows[i][j + 3] = correction[j + 1].clone();
                }
            }
            if co == 6 {
                mixed_honors(&mut rows, 1817.492);
            }
        }
        let mut roles = [0.; 4];
        for row in &rows {
            roles[row[1].as_u64().unwrap() as usize] += row[3].as_f64().unwrap();
        }
        assert_eq!(rows.len(), result.hits.len(), "{id}/{co}");
        for h in &result.hits {
            let i = rows
                .iter()
                .position(|row| {
                    row[0] == h.at.time.ticks()
                        && row[1] == h.role
                        && row[2].as_u64() == h.index.map(|i| i as u64)
                })
                .unwrap_or_else(|| panic!("{id}/{co} missing {h:?}"));
            let row = rows.remove(i);
            let key = format!(
                "{id}/{co} {} {}.{} {:?}",
                h.at.time.ticks(),
                h.action,
                h.part,
                h.index
            );
            // The legacy Yae backend discarded Valeriy C6's +10% Electro
            // CR only on its stellar branch. Keep the raw legacy comparison
            // and derive the corrected expectation from both observed ends.
            let mut adjusted = 0.;
            if id == "beacon" && co == 6 && h.role == 3 && h.index == Some(16) {
                let diff = row[5].as_f64().unwrap() - row[4].as_f64().unwrap();
                close(
                    "legacy CR",
                    (row[3].as_f64().unwrap() - row[4].as_f64().unwrap()) / diff,
                    0.242,
                );
                close(
                    "C6 Electro CR",
                    (h.damage.expectation - h.damage.non_critical) / diff,
                    0.342,
                );
                adjusted = 0.1 * diff;
                correction += adjusted;
                corrected += 1;
            }
            for (j, actual) in [
                h.damage.expectation,
                h.damage.non_critical,
                h.damage.critical,
            ]
            .into_iter()
            .enumerate()
            {
                close(
                    &format!("{key} damage[{j}]"),
                    actual,
                    row[j + 3].as_f64().unwrap() + if j == 0 { adjusted } else { 0. },
                );
            }
        }
        if id == "beacon" && co == 6 {
            assert_eq!(corrected, 5);
        }
        roles[3] += correction;
        let total = roles.iter().sum();
        close("total", result.damage, total);
        close(
            "DPS",
            result.dps,
            total / (want["damage"].as_f64().unwrap() / want["dps"].as_f64().unwrap()),
        );
        for i in 0..4 {
            close("role", result.contributions[i], roles[i]);
        }
        let mut heals: Vec<_> = want["heals"].as_array().unwrap().iter().collect();
        assert_eq!(result.heals.len(), heals.len(), "heals {id}/{co}");
        for h in &result.heals {
            let index = heals
                .iter()
                .position(|row| row[0] == h.at.time.ticks() && row[1] == h.role)
                .unwrap();
            let row = heals.remove(index);
            let key = format!("{id}/{co} {} {}", h.at.time.ticks(), h.healing);
            close(&key, h.raw, row[2].as_f64().unwrap());
            close(&key, h.applied, row[3].as_f64().unwrap());
        }
    }
}

macro_rules! reference {
    ($test:ident,$id:literal) => {
        #[test]
        fn $test() {
            compare(
                $id,
                include_str!(concat!(
                    "../../docs/specs/native-rust-kernel/baseline/team-stellar-",
                    $id,
                    "-input.json"
                )),
                include_str!(concat!(
                    "../../docs/specs/native-rust-kernel/baseline/team-stellar-",
                    $id,
                    "-scores.json"
                )),
            );
        }
    };
}

reference!(hunter_precision_and_herald, "hunter");
reference!(sakura_rank_and_qiqi_talisman, "sakura");
reference!(mitya_core_and_valeriy_directive, "beacon");
reference!(honors_and_cryogenic_javelins, "cryo");
reference!(vesna_swirl_and_vortex, "swirl");
reference!(odette_burst_and_swirl, "vortex");

#[test]
fn tearsong_front_and_back_counters_include_stellar_contributors() {
    let mut team = input(
        include_str!("../../docs/specs/native-rust-kernel/baseline/team-stellar-swirl-input.json"),
        &serde_json::from_str::<Value>(include_str!(
            "../../docs/specs/native-rust-kernel/baseline/team-stellar-swirl-scores.json"
        ))
        .unwrap()["0"],
    );
    // Saturate the 6,500 flat bonus without changing any attack or mastery.
    team.profiles[1].artifacts[0].main_stat = ("HPFixed".into(), 50000.);
    let report = evaluate(&team, &[]).unwrap();
    for (pool, count, first, last) in [
        ("vodyanitsa.a4.front", 25, 16950, 55050),
        ("vodyanitsa.a4.back", 10, 15750, 38250),
    ] {
        let changes: Vec<_> = report
            .resources
            .iter()
            .filter(|r| r.resource == pool && r.before > r.after)
            .collect();
        assert_eq!(changes.len(), count);
        assert_eq!(changes[0].at.time.ticks(), first);
        assert_eq!(changes[count - 1].at.time.ticks(), last);
        assert_eq!(changes[count - 1].after, 0.);
    }
    let damage = |time| {
        report
            .hits
            .iter()
            .find(|h| h.at.time.ticks() == time && h.role == 0)
            .unwrap()
            .damage
            .non_critical
    };
    // Two adjacent contacts have the same skill and buffs. Only the first
    // still has a use. 6,500 flat is multiplied by the live resistance 1.275.
    close(
        "last front use",
        damage(55050) - damage(55425),
        6500. * 1.275,
    );
    close("legacy high HP", report.damage, 598196.1888129379);
}

#[test]
fn valeriy_c6_applies_after_the_trigger_and_expires_at_seven_seconds() {
    use kuutar_core::timeline::{Position, Time};
    let scores: Value = serde_json::from_str(include_str!(
        "../../docs/specs/native-rust-kernel/baseline/team-stellar-beacon-scores.json"
    ))
    .unwrap();
    let team = input(
        include_str!("../../docs/specs/native-rust-kernel/baseline/team-stellar-beacon-input.json"),
        &scores["6"],
    );
    let compiled = team.rotation.compile().unwrap();
    let buff = compiled
        .windows
        .iter()
        .find(|w| w.key == "valeriy.c6")
        .unwrap();
    assert!(!buff.covers(Position {
        step: buff.start.step - 1,
        ..buff.start
    }));
    assert!(buff.covers(buff.start));
    assert!(buff.covers(Position {
        time: buff.start.time + Time::ms(6999),
        ..buff.start
    }));
    assert!(!buff.covers(Position {
        time: buff.start.time + Time::ms(7000),
        ..buff.start
    }));
}
