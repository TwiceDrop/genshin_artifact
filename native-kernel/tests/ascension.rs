use mona_native::execute_json;
use serde_json::json;

#[test]
fn ascension_hp_uses_only_critical_levels_and_preserves_both_sides() {
    let rows = execute_json(r#"{"operation":"ascension_hp"}"#).unwrap();
    let by_character = rows.as_object().unwrap();
    assert_eq!(by_character.len(), 145);
    for (name, by_level) in by_character {
        assert_eq!(by_level.as_object().unwrap().len(), 6, "{name}");
        for key in ["20", "40", "50", "60", "70", "80"] {
            let pair = by_level[key].as_array().unwrap();
            assert_eq!(pair.len(), 2);
            assert!(
                pair[0].as_f64().unwrap() < pair[1].as_f64().unwrap(),
                "{name} {key}"
            );
        }
    }
    for (name, level, before, after) in [
        ("Kaeya", "20", 2506., 3235.),
        ("Illuga", "40", 4982., 5514.),
        ("HuTao", "50", 8042., 9026.),
        ("Vesna", "60", 8603., 9232.),
        ("AetherCryo", "70", 8401., 8885.),
        ("Illuga", "80", 10602., 11134.),
    ] {
        assert_eq!(rows[name][level], json!([before, after]));
    }
}
