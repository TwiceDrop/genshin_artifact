//! Intrinsic growth only. Talent and weapon effects are applied by the caller.
use crate::timeline::Element;

#[rustfmt::skip]
mod tables;

#[derive(Clone, Debug, PartialEq)]
pub struct BaseCharacter {
    pub hp: f64,
    pub atk: f64,
    pub def: f64,
    pub weapon: String,
    pub element: Element,
    pub extra: Option<(String, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BaseWeapon {
    pub atk: f64,
    pub kind: String,
    pub extra: Option<(String, f64)>,
}

struct CharacterData {
    weapon: &'static str,
    element: Element,
    base: [Growth; 3],
    extra: (&'static str, [f64; 7]),
}

struct WeaponData {
    kind: &'static str,
    attack: Growth,
    extra: Option<(&'static str, Secondary)>,
}

enum Growth {
    Anchors(&'static [f64]),
    Rows(&'static [u16]),
}

enum Secondary {
    Steps(&'static [f64; 8]),
    Rows(&'static [f64; 96]),
}

struct Level {
    stage: usize,
    row: usize,
}

const BREAKS: [u8; 6] = [20, 40, 50, 60, 70, 80];

impl Level {
    fn new(level: u8, ascend: bool, max: u8) -> Option<Self> {
        if !(1..=max).contains(&level) || ascend && !BREAKS.contains(&level) {
            return None;
        }
        let stage = BREAKS.partition_point(|&n| (n, false) < (level, ascend));
        Some(Self {
            stage,
            row: usize::from(level) - 1 + stage,
        })
    }

    fn value(&self, growth: &Growth) -> f64 {
        // Inserting before/after rows makes an ascension a jump, not a slope.
        const KNOTS: [usize; 15] = [0, 19, 20, 40, 41, 51, 52, 62, 63, 73, 74, 84, 85, 95, 105];
        match growth {
            Growth::Rows(values) => f64::from(values[self.row]),
            Growth::Anchors(values) => {
                let start = if self.row > 95 { 13 } else { self.stage * 2 };
                let delta = values[start + 1] - values[start];
                let span = KNOTS[start + 1] - KNOTS[start];
                values[start] + delta * (self.row - KNOTS[start]) as f64 / span as f64
            }
        }
    }

    fn secondary(&self, series: &Secondary) -> f64 {
        match series {
            Secondary::Rows(values) => values[self.row],
            Secondary::Steps(values) => {
                const LEVELS: [usize; 8] = [1, 20, 40, 50, 60, 70, 80, 90];
                let level = self.row + 1 - self.stage;
                let start = LEVELS[self.stage];
                let end = LEVELS[self.stage + 1];
                // The published series has a separate Lv1 value. Its Lv2–4
                // bucket is the zero multiple of five, before the Lv1 anchor.
                let step = if level == 1 { 1 } else { level / 5 * 5 };
                let fraction = (step as f64 - start as f64) / (end - start) as f64;
                values[self.stage] + (values[self.stage + 1] - values[self.stage]) * fraction
            }
        }
    }
}

fn lookup<'a, T>(table: &'a [(&str, T)], name: &str) -> Option<&'a T> {
    let i = table.binary_search_by(|(key, _)| key.cmp(&name)).ok()?;
    Some(&table[i].1)
}

pub fn character(name: &str, level: u8, ascend: bool) -> Option<BaseCharacter> {
    let at = Level::new(level, ascend, 100)?;
    let row = lookup(tables::CHARACTERS, name)?;
    let [hp, atk, def] = row.base.each_ref().map(|curve| at.value(curve));
    let (key, values) = row.extra;
    let value = values[at.stage];
    Some(BaseCharacter {
        hp,
        atk,
        def,
        weapon: row.weapon.to_owned(),
        element: row.element,
        extra: (value != 0.).then(|| (key.to_owned(), value)),
    })
}

/// Static base HP only. Imports can identify an ascension without passing
/// any account, snapshot, weapon or equipment information over the bridge.
pub(crate) fn ascension_hp() -> serde_json::Value {
    let mut rows = serde_json::Map::new();
    for &(name, _) in tables::CHARACTERS {
        let mut levels = serde_json::Map::new();
        for level in BREAKS {
            let pair = [false, true].map(|ascend| {
                character(name, level, ascend)
                    .expect("catalog entry at a known ascension level")
                    .hp
            });
            levels.insert(level.to_string(), serde_json::json!(pair));
        }
        rows.insert(name.to_owned(), levels.into());
    }
    rows.into()
}

// Some expanded weapons are available through two different data families.
// Only these six characters used the direct extension rows in the baseline.
pub(crate) fn uses_extension(owner: &str) -> bool {
    matches!(
        owner,
        "Vesna" | "Vodyanitsa" | "Mitya" | "Valeriy" | "Anastasya" | "Danica"
    )
}

pub fn weapon(name: &str, level: u8, ascend: bool) -> Option<BaseWeapon> {
    let mut base = extension_weapon(name, level, ascend)?;
    if let Some((_, value)) = &mut base.extra {
        *value += tables::published_secondary_offset(name);
    }
    Some(base)
}

pub(crate) fn extension_weapon(name: &str, level: u8, ascend: bool) -> Option<BaseWeapon> {
    let at = Level::new(level, ascend, 90)?;
    let row = lookup(tables::WEAPONS, name)?;
    Some(BaseWeapon {
        atk: at.value(&row.attack),
        kind: row.kind.to_owned(),
        extra: row
            .extra
            .as_ref()
            .map(|(key, series)| ((*key).to_owned(), at.secondary(series))),
    })
}
