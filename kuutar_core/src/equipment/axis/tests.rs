use super::*;
use crate::{
    equipment::sets::Sets,
    input::Slot,
    panel::{Piece, Stat::*},
};
use serde_json::Value;

fn position(ms: u64) -> Position {
    Position {
        time: Time::ms(ms),
        root: 0,
        order: 0,
        step: 0,
    }
}

fn setup() -> (Team, Compiled, Rules) {
    let mut raw: Value = serde_json::from_str(include_str!(
        "../../../../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json"
    ))
    .unwrap();
    let team: Team = serde_json::from_value(raw["team"].take()).unwrap();
    let compiled = team.rotation.compile().unwrap();
    let rules = Rules::new(
        &team,
        &compiled,
        [Element::Cryo, Element::Hydro, Element::Cryo, Element::Hydro],
    );
    (team, compiled, rules)
}

fn wearing(name: &str, count: usize) -> Panel {
    let mut sets = Sets::prepare(None, true, Element::Cryo).unwrap();
    sets.team = true;
    let mut p = Panel::new(false);
    sets.apply(
        &mut p,
        &Piece {
            id: 1,
            slot: Slot::Flower,
            set: name.into(),
            rolls: vec![],
        },
        count,
    )
    .unwrap();
    p
}

#[test]
fn tenacity_begins_after_the_trigger_and_ignores_hits_during_its_cooldown() {
    let (_, compiled, mut rules) = setup();
    rules.facts.roles[1].hits = [100, 599, 600]
        .map(|ms| facts::Hit {
            at: position(ms),
            on: false,
            kind: Kind::Skill,
            element: Element::Hydro,
        })
        .into();
    let sample = |ms| {
        let mut p = std::array::from_fn(|_| Panel::new(false));
        p[1] = wearing("TenacityOfTheMillelith", 4);
        rules.set_panels(&compiled, &mut p, position(ms), Health::default());
        (p[0][ATKPercentage], p[0][ShieldStrength])
    };
    assert_eq!(sample(100), (0., 0.));
    assert_eq!(sample(101), (0.20, 0.30));
    // The accepted refresh at 600ms is the only one covering 3599ms.
    assert_eq!(sample(3599), (0.20, 0.30));
    assert_eq!(sample(3600), (0., 0.));
}

#[test]
fn hunter_stacks_count_active_hp_changes_and_follow_the_equipped_candidate() {
    let (_, compiled, rules) = setup();
    for count in [3, 4, 3] {
        let mut p = std::array::from_fn(|_| Panel::new(false));
        p[0] = wearing("MarechausseeHunter", count);
        let mut hp = Health::default();
        for (ms, active, ratio) in [
            (0, 1, 0.8),
            (100, 0, 0.9),
            (200, 0, 0.8),
            (300, 0, 0.9),
            (400, 0, 1.),
        ] {
            let before = hp;
            hp.ratios[0] = ratio;
            rules.health(&p, &mut hp, &before, position(ms), active);
            let mut current = p.clone();
            rules.set_panels(&compiled, &mut current, position(ms), hp);
            let stacks = if count == 4 { (ms / 100).min(3) } else { 0 };
            assert_eq!(current[0][CriticalRate], 0.05 + 0.12 * stacks as f64);
        }
        rules.set_panels(&compiled, &mut p, position(5400), hp);
        assert_eq!(p[0][CriticalRate], 0.05);
    }
}

#[test]
fn song_records_overheal_and_consumes_exactly_five_eligible_targets() {
    let mut log = recovery::Recordings::default();
    let gear = wearing("SongOfDaysPast", 4);
    log.record(&gear, 2, position(200), 12000.);
    log.record(&gear, 2, position(6199), 8000.);
    let mut song = log.song();
    assert_eq!(song.use_hit(position(6199), true, "normal", 2).0, 0);
    assert_eq!(song.use_hit(position(6200), false, "normal", 1).0, 0);
    assert_eq!(song.use_hit(position(6200), true, "equipment", 1).0, 0);
    assert_eq!(song.use_hit(position(6200), true, "normal", 3), (3, 1200.));
    assert_eq!(song.use_hit(position(6500), true, "skill", 4), (2, 1200.));
    assert_eq!(song.use_hit(position(6800), true, "burst", 1).0, 0);
}

#[test]
fn clam_caps_recording_ignores_crit_and_defense_and_keeps_physical_resistance() {
    let (team, compiled, rules) = setup();
    let mut log = recovery::Recordings::default();
    let gear = wearing("OceanHuedClam", 4);
    log.record(&gear, 2, position(0), 20000.);
    log.record(&gear, 2, position(2999), 25000.);
    log.record(&gear, 2, position(3000), 5000.);
    log.record(&gear, 2, position(3500), 1500.);
    assert_eq!(
        log.bubbles,
        vec![(Time::ms(3000), 2, 45000.), (Time::ms(6500), 2, 1500.)]
    );
    let pulse = Pulse::bubble(log.bubbles[0]);
    let mut source = std::array::from_fn(|_| Panel::new(false));
    source[2].add("test", CriticalRate, 1.);
    source[2].add("test", PhysicalBonus, 2.);
    let (factors, _) = rules.factors(&team, &compiled, &pulse, 0, &source);
    let damage = factors.damage(false, pulse.name).unwrap();
    assert_eq!(damage.non_critical, 24300.);
    assert_eq!(damage.critical, 24300.);
    assert_eq!(damage.expectation, 24300.);
}

#[test]
fn probabilistic_weapons_only_retry_on_paths_whose_cooldown_has_expired() {
    let (mut team, compiled, mut rules) = setup();
    team.profiles[0].weapon.name = "FilletBlade".into();
    rules.facts.roles[0].hits = [100, 500, 15100]
        .map(|ms| facts::Hit {
            at: position(ms),
            on: true,
            kind: Kind::Normal,
            element: Element::Physical,
        })
        .into();
    let pulses = damage::compile(&team, &rules.facts, &compiled);
    // At t=15.1s only the second proc (25%) can still be on cooldown.
    assert_eq!(
        pulses.iter().map(|p| p.probability).collect::<Vec<_>>(),
        vec![0.5, 0.25, 0.375]
    );
    assert_eq!(pulses[0].at.time, Time::ms(100) + Time::frames(1));
    assert_eq!(pulses[0].snapshot.unwrap().time, Time::ms(100));
}
