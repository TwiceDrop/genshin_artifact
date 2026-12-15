use mona_native::{
    catalog::{character, weapon},
    timeline::Element,
};
use serde_json::Value;

#[test]
fn amber_and_citlali_are_base_values_before_gear_buffs_and_talents() {
    let amber = character("Amber", 90, false).unwrap();
    assert_eq!((amber.hp, amber.atk, amber.def), (9461., 223., 601.));
    assert_eq!(
        (amber.element, amber.weapon.as_str()),
        (Element::Pyro, "Bow")
    );
    assert_eq!(amber.extra, Some(("ATKPercentage".into(), 0.24)));
    let citlali = character("Citlali", 90, false).unwrap();
    assert_eq!((citlali.hp, citlali.atk, citlali.def), (11634., 127., 763.));
    assert_eq!(citlali.extra, Some(("ElementalMastery".into(), 115.)));
    for name in [
        "ApprenticesNotes",
        "HuntersBow",
        "WasterGreatsword",
        "DullBlade",
    ] {
        let arm = weapon(name, 90, false).unwrap();
        assert_eq!((arm.atk, arm.extra), (185., None));
    }
}

#[test]
fn ascent_has_distinct_rows_and_keeps_the_weapon_passive_out() {
    let before = character("Kaeya", 40, false).unwrap();
    let after = character("Kaeya", 40, true).unwrap();
    assert_eq!((before.hp, before.atk, before.def), (4846., 93., 330.));
    assert_eq!((after.hp, after.atk, after.def), (5364., 103., 365.));
    assert_eq!(before.extra, None);
    assert_eq!(after.extra, Some(("Recharge".into(), 0.067)));
    let sun = weapon("AThousandBlazingSuns", 90, false).unwrap();
    assert_eq!(sun.kind, "Claymore");
    assert_eq!(sun.atk, 741.);
    assert_eq!(sun.extra, Some(("CriticalRate".into(), 0.1103)));
}

#[test]
fn intermediate_levels_keep_the_precision_of_the_combat_table() {
    let amber = character("Amber", 43, false).unwrap();
    assert_eq!((amber.hp, amber.atk, amber.def), (4557.5, 107.5, 289.3));
    let mavuika = character("Mavuika", 90, false).unwrap();
    assert_eq!(
        (mavuika.hp, mavuika.atk, mavuika.def),
        (12552., 359., 791.61)
    );
    let queen = character("Anastasya", 43, false).unwrap();
    assert_eq!((queen.hp, queen.atk, queen.def), (5982., 167., 366.));
    assert_eq!(weapon("DullBlade", 43, false).unwrap().atk, 118.1);
    let silver = weapon("Silverdawn", 5, false).unwrap();
    assert_eq!(silver.atk, 65.);
    assert_eq!(silver.extra, Some(("CriticalDamage".into(), 0.112)));
    let lauma = character("Lauma", 90, false).unwrap();
    assert_eq!(lauma.extra, Some(("ElementalMastery".into(), 115.)));
}

#[test]
fn the_pinned_directory_resolves_including_both_travelers_and_level_caps() {
    let source = include_str!("../../docs/specs/native-rust-kernel/baseline/catalog.json");
    let directory: Value = serde_json::from_str(source).unwrap();
    let mut counts = [0, 0];
    for (element, group) in directory["characters"].as_object().unwrap() {
        for name in group.as_array().unwrap() {
            let name = name.as_str().unwrap();
            let row = character(name, 100, false).unwrap();
            assert_eq!(
                serde_json::to_value(row.element).unwrap(),
                element.as_str(),
                "{name}"
            );
            counts[0] += 1;
        }
    }
    for (kind, group) in directory["weapons"].as_object().unwrap() {
        for name in group.as_array().unwrap() {
            let name = name.as_str().unwrap();
            assert_eq!(weapon(name, 90, false).unwrap().kind, *kind, "{name}");
            counts[1] += 1;
        }
    }
    assert_eq!(counts, [145, 259]);
    assert!(character("unknown", 90, false).is_none());
    assert!(weapon("unknown", 1, false).is_none());
    assert!(character("Amber", 0, false).is_none());
    assert!(character("Amber", 101, false).is_none());
    assert!(weapon("HuntersBow", 91, false).is_none());
}

fn compare(row: &str, values: &[f64], extra: Option<(String, f64)>, expected: &Value) {
    let close = |field: usize, actual: f64, value: &Value| {
        let reference = value.as_f64().unwrap();
        assert!(
            (actual - reference).abs() <= 1e-8 * reference.abs().max(1.),
            "{row}, field {field}: {actual} != {reference}"
        );
    };
    for (i, value) in values.iter().enumerate() {
        close(i, *value, &expected[i]);
    }
    let stat = &expected[values.len()];
    if let Some((key, amount)) = extra {
        assert_eq!(stat[0], key, "{row}, bonus type");
        close(values.len(), amount, &stat[1]);
    } else {
        assert!(stat.is_null(), "{row}, missing {stat}");
    }
}

// Only this comparison requires the separately generated reference data.
#[test]
#[ignore = "generate with node beta-tools/native-baseline/catalog-reference.mjs"]
fn all_ascension_rows_match_the_synthetic_panel_reference() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.cache/test/native-catalog/reference.json"
    );
    let fixture: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let mut count = 0;
    for (kind, max) in [("characters", 100), ("weapons", 90)] {
        for (name, cases) in fixture[kind].as_object().unwrap() {
            let mut rows = cases.as_array().unwrap().iter();
            for level in 1..=max {
                for ascend in [false, true] {
                    if ascend && !matches!(level, 20 | 40 | 50 | 60 | 70 | 80) {
                        continue;
                    }
                    let label = format!("{name} L{level} ascend={ascend}");
                    let expected = rows.next().unwrap();
                    if kind == "characters" {
                        let c = character(name, level, ascend).unwrap();
                        compare(&label, &[c.hp, c.atk, c.def], c.extra, expected);
                    } else {
                        let w = weapon(name, level, ascend).unwrap();
                        compare(&label, &[w.atk], w.extra, expected);
                    }
                    count += 1;
                }
            }
            assert!(rows.next().is_none(), "{name} additional reference rows");
        }
    }
    assert_eq!(count, 40234);
}
