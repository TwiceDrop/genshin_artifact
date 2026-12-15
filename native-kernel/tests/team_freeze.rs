use mona_native::team::{evaluate, Team};
use serde_json::Value;

const SONG: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json");
const OMEN: &str =
    include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-omen-input.json");

fn close(key: &str, got: f64, want: f64) {
    assert!(
        (got - want).abs() <= 1e-6_f64.max(want.abs() * 1e-9),
        "{key} got {got}, expected {want}"
    );
}

fn request(raw: &str) -> Team {
    let input: Value = serde_json::from_str(raw).unwrap();
    serde_json::from_value(input["team"].clone()).unwrap()
}

fn compare(input: &str, rows: &str) {
    let rows: Value = serde_json::from_str(rows).unwrap();
    for co in [0, 6] {
        let want = &rows[co.to_string()];
        let mut team = request(input);
        team.rotation.characters = serde_json::from_value(want["characters"].clone()).unwrap();
        for (i, p) in team.profiles.iter_mut().enumerate() {
            p.character = team.rotation.characters[i].clone();
        }
        let report = evaluate(&team, &[]).unwrap();
        let mut events: Vec<_> = want["hits"]
            .as_array()
            .unwrap()
            .iter()
            .zip(want["health"].as_array().unwrap())
            .collect();
        assert_eq!(events.len(), report.hits.len());
        for event in &report.hits {
            let location = events
                .iter()
                .position(|(h, _)| {
                    h[0] == event.at.time.ticks()
                        && h[1] == event.role
                        && h[2].as_u64() == event.index.map(|i| i as u64)
                })
                .unwrap_or_else(|| panic!("unexpected hit {event:?}"));
            let (row, state) = events.remove(location);
            let key = format!(
                "C{co} {} {}.{} {:?}",
                event.at.time.ticks(),
                event.action,
                event.part,
                event.index
            );
            let hp = event.health;
            for (i, value) in [hp.fanfare, hp.overflow]
                .into_iter()
                .chain(hp.ratios)
                .enumerate()
            {
                close(
                    &format!("{key} health[{i}]"),
                    value,
                    state[i].as_f64().unwrap(),
                );
            }
            for (i, value) in [
                event.damage.expectation,
                event.damage.non_critical,
                event.damage.critical,
            ]
            .into_iter()
            .enumerate()
            {
                close(
                    &format!("{key} damage[{i}]"),
                    value,
                    row[3 + i].as_f64().unwrap(),
                );
            }
        }
        let heals = want["heals"].as_array().unwrap();
        assert_eq!(heals.len(), report.heals.len());
        for (h, row) in report.heals.iter().zip(heals) {
            assert_eq!(h.at.time.ticks(), row[0].as_u64().unwrap());
            assert_eq!(h.role, row[1].as_u64().unwrap() as usize);
            close(
                &format!("{} raw {}", h.at.time.ticks(), h.healing),
                h.raw,
                row[2].as_f64().unwrap(),
            );
            close("actual healing", h.applied, row[3].as_f64().unwrap());
        }
        close("total", report.damage, want["damage"].as_f64().unwrap());
        close("DPS", report.dps, want["dps"].as_f64().unwrap());
        for i in 0..4 {
            close(
                "contribution",
                report.contributions[i],
                want["contributions"][i].as_f64().unwrap(),
            );
        }
    }
}

#[test]
fn hydro_song_healing_and_salon_follow_the_shot_clock() {
    compare(
        SONG,
        include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-song-scores.json"),
    );
}

#[test]
fn mona_omen_bubble_and_fanfare_follow_each_target() {
    compare(
        OMEN,
        include_str!("../../docs/specs/native-rust-kernel/baseline/team-freeze-omen-scores.json"),
    );
}

#[test]
fn escoffier_healing_trials_are_once_per_tick_and_stop_after_seven_wins() {
    let mut input = request(SONG);
    input.rotation.characters[2].constellation = 4;
    input.profiles[2].character.constellation = 4;
    let win = evaluate(&input, &[true; 7]).unwrap();
    let miss = evaluate(&input, &[]).unwrap();
    assert_eq!(win.rolls.len(), 7);
    assert!(miss.rolls.len() > 7);
    let wins = win
        .heals
        .iter()
        .filter(|h| h.healing == "escoffier.tick")
        .collect::<Vec<_>>();
    let misses = miss
        .heals
        .iter()
        .filter(|h| h.healing == "escoffier.tick")
        .collect::<Vec<_>>();
    close("first success", wins[0].raw, 2. * misses[0].raw);
    assert!(win
        .rolls
        .iter()
        .all(|r| r.taken && r.probability > 0. && r.probability < 1.));
    assert!(miss.rolls.iter().all(|r| !r.taken));
    assert!(win.rolls.windows(2).all(|pair| pair[0].key != pair[1].key));
}
