use crate::{
    input::{Artifact, Slot},
    panel::{Panel, Piece, Stat},
};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};

/// Inventory metadata is never attached to a piece used by the calculator.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InventoryItem {
    #[serde(flatten)]
    pub artifact: Artifact,
    omit: Option<bool>,
    #[serde(alias = "equipped_by")]
    owner: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Filter {
    sand_main_stat: Option<Vec<String>>,
    goblet_main_stat: Option<Vec<String>>,
    head_main_stat: Option<Vec<String>>,
    min_artifact_level: Option<u8>,
    min_star: Option<u8>,
    excluded_ids: Option<HashSet<u64>>,
    reserved_ids: Option<HashSet<u64>>,
    exclude_equipped: Option<bool>,
    excluded_owners: Option<HashSet<String>>,
    excluded_sets: Option<HashSet<String>>,
}

impl Filter {
    pub fn accepts(&self, entry: &InventoryItem, current: &str) -> bool {
        self.accepts_for(entry, &[current])
    }

    pub fn accepts_for(&self, entry: &InventoryItem, current: &[&str]) -> bool {
        let a = &entry.artifact;
        let main = match a.slot {
            Slot::Sand => &self.sand_main_stat,
            Slot::Goblet => &self.goblet_main_stat,
            Slot::Head => &self.head_main_stat,
            _ => &None,
        };
        let occupied = entry.owner.as_deref().is_some_and(|owner| {
            !owner.is_empty()
                && !current.contains(&owner)
                && (self.exclude_equipped == Some(true)
                    || self
                        .excluded_owners
                        .as_ref()
                        .is_some_and(|owners| owners.contains(owner)))
        });
        entry.omit != Some(true)
            && !occupied
            && !self
                .excluded_ids
                .as_ref()
                .is_some_and(|ids| ids.contains(&a.id))
            && !self
                .reserved_ids
                .as_ref()
                .is_some_and(|ids| ids.contains(&a.id))
            && !self
                .excluded_sets
                .as_ref()
                .is_some_and(|sets| sets.contains(&a.set_name))
            && self.min_star.is_none_or(|n| a.star >= n)
            && self.min_artifact_level.is_none_or(|n| a.level >= n)
            && main
                .as_ref()
                .is_none_or(|names| names.is_empty() || names.contains(&a.main_stat.0))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Metric {
    Hp,
    Atk,
    Def,
    ElementalMastery,
    Recharge,
    Critical,
    CriticalDamage,
}

impl Metric {
    pub fn read(self, p: &Panel) -> f64 {
        p[self.stat()]
    }

    pub(super) fn stat(self) -> Stat {
        match self {
            Self::Hp => Stat::HP,
            Self::Atk => Stat::ATK,
            Self::Def => Stat::DEF,
            Self::ElementalMastery => Stat::ReactionMastery,
            Self::Recharge => Stat::Recharge,
            Self::Critical => Stat::CriticalRate,
            Self::CriticalDamage => Stat::CriticalDamage,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bounds {
    pub(crate) min: Option<f64>,
    pub(crate) max: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Direction {
    Asc,
    Desc,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum PanelKind {
    Panel,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PanelGoal {
    #[serde(rename = "kind")]
    _kind: PanelKind,
    pub(super) metric: Metric,
    pub(super) direction: Direction,
    #[serde(rename = "minArtifactLevel", alias = "min_artifact_level")]
    pub min_level: Option<u8>,
    #[serde(default)]
    bounds: BTreeMap<Metric, Bounds>,
}

impl PanelGoal {
    pub fn intersects(&self, low: &Panel, high: &Panel) -> bool {
        self.bounds.iter().all(|(&metric, b)| {
            b.min.is_none_or(|n| metric.read(high) >= n)
                && b.max.is_none_or(|n| metric.read(low) <= n)
        })
    }
}

#[derive(Default, Deserialize, serde::Serialize)]
pub(crate) enum SetMode {
    #[default]
    Any,
    Set2(String),
    Set4(String),
    Set22([String; 2]),
    Selection(SetSelection),
}

#[derive(Deserialize, serde::Serialize)]
pub(crate) struct SetSelection {
    names: std::collections::BTreeSet<String>,
    four: bool,
    pairs: bool,
    loose: bool,
}

impl SetSelection {
    /// Partial prefixes may fill each remaining slot with any set. At zero
    /// remaining slots this is exact, including 5, 3+2 and a lone pair.
    pub fn reachable<'a>(&self, sets: impl Iterator<Item = &'a str>, remaining: usize) -> bool {
        let mut counts = [("", 0usize); 5];
        let mut used = 0;
        for name in sets {
            if name == "Empty" || (!self.names.is_empty() && !self.names.contains(name)) {
                continue;
            }
            if let Some((_, count)) = counts[..used].iter_mut().find(|(s, _)| *s == name) {
                *count += 1;
            } else {
                counts[used] = (name, 1);
                used += 1;
            }
        }
        let mut largest = 0;
        let mut second = 0;
        for &(_, n) in &counts[..used] {
            if n > largest {
                second = largest;
                largest = n;
            } else {
                second = second.max(n);
            }
        }
        (self.four && largest + remaining >= 4)
            || (self.pairs && self.names.len() != 1 && largest.min(2) + second.min(2) + remaining >= 4)
            || (self.loose && self.names.is_empty() && largest < 4 && second < 2)
    }
}

impl SetMode {
    /// Check a finished loadout. Empty slots cannot contribute more pieces.
    pub fn accepts(&self, gear: &[&Piece]) -> bool {
        match self {
            Self::Any => true,
            Self::Selection(selection) => {
                selection.reachable(gear.iter().map(|piece| &*piece.set), 0)
            }
            _ => {
                let mut masks = [0; 5];
                for piece in gear {
                    masks[piece.slot as usize] = self.mask(&piece.set);
                }
                self.reachable(masks)
            }
        }
    }

    /// Each slot offers one bit per required set. For two sets, the
    /// individual capacities and their union are necessary and sufficient.
    pub fn mask(&self, name: &str) -> u8 {
        match self {
            Self::Any | Self::Selection(_) => 0,
            Self::Set2(a) | Self::Set4(a) => u8::from(name == a),
            Self::Set22([a, b]) => u8::from(name == a) | (u8::from(name == b) << 1),
        }
    }

    pub fn reachable(&self, masks: [u8; 5]) -> bool {
        let available = |bits| masks.iter().filter(|&&m| m & bits != 0).count();
        match self {
            // Selection uses actual set identities rather than two fixed bits.
            Self::Any | Self::Selection(_) => true,
            Self::Set2(_) => available(1) >= 2,
            Self::Set4(_) => available(1) >= 4,
            Self::Set22(_) => available(1) >= 2 && available(2) >= 2 && available(3) >= 4,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Constraints {
    #[serde(default)]
    pub set_mode: SetMode,
    hp_min: Option<f64>,
    atk_min: Option<f64>,
    def_min: Option<f64>,
    recharge_min: Option<f64>,
    crit_min: Option<f64>,
    #[serde(alias = "crit_damage_min")]
    crit_dmg_min: Option<f64>,
    em_min: Option<f64>,
    panel_max: Option<BTreeMap<Metric, Option<f64>>>,
}

impl Constraints {
    pub(super) fn has_ceiling(&self) -> bool {
        self.panel_max
            .as_ref()
            .is_some_and(|limits| limits.values().any(Option::is_some))
    }

    /// Include the requested panel dimensions when choosing a partition.
    /// This affects work order only. The normal thresholds are always used.
    pub(super) fn split_features(&self, features: &mut Vec<Stat>) {
        use Stat::*;
        for (metric, min, stats) in [
            (Metric::Hp, self.hp_min, &[HPFixed, HPPercentage][..]),
            (Metric::Atk, self.atk_min, &[ATKFixed, ATKPercentage]),
            (Metric::Def, self.def_min, &[DEFFixed, DEFPercentage]),
            (Metric::Critical, self.crit_min, &[CriticalRate]),
            (Metric::CriticalDamage, self.crit_dmg_min, &[CriticalDamage]),
            (Metric::ElementalMastery, self.em_min, &[ElementalMastery]),
            (Metric::Recharge, self.recharge_min, &[Recharge]),
        ] {
            let ceiling = self
                .panel_max
                .as_ref()
                .and_then(|m| m.get(&metric))
                .is_some_and(Option::is_some);
            if ceiling || min.is_some_and(|n| n > 0.) {
                features.extend_from_slice(stats);
            }
        }
    }

    fn limits(&self) -> impl Iterator<Item = (Metric, Bounds)> + '_ {
        use Metric::*;
        [
            (Hp, self.hp_min),
            (Atk, self.atk_min),
            (Def, self.def_min),
            (ElementalMastery, self.em_min),
            (Recharge, self.recharge_min),
            (Critical, self.crit_min),
            (CriticalDamage, self.crit_dmg_min),
        ]
        .into_iter()
        .filter_map(|(metric, min)| {
            let max = self
                .panel_max
                .as_ref()
                .and_then(|m| m.get(&metric))
                .copied()
                .flatten();
            (min.is_some() || max.is_some()).then_some((metric, Bounds { min, max }))
        })
    }

    pub(crate) fn roster_bounds(&self) -> BTreeMap<Metric, Bounds> {
        self.limits().collect()
    }

    /// Dynamic scoring ranks otherwise infeasible builds by the summed
    /// relative gaps on the seven displayed stats.
    pub(crate) fn score_violation(&self, panel: &Panel) -> f64 {
        let mut sum = 0.;
        for (metric, Bounds { min, max }) in self.limits() {
            let v = metric.read(panel);
            let gap = if let Some(lower) = min.filter(|n| *n > 0. && v < *n) {
                (lower - v) / lower
            } else if let Some(upper) = max.filter(|n| v > *n) {
                (v - upper) / if upper == 0. { 1. } else { upper.abs() }
            } else {
                0.
            };
            if gap > 32. * f64::EPSILON {
                sum += gap;
            }
        }
        sum
    }

    /// A search with only the usual zero floors and 100% ER gains little
    /// from constructing interval panels. This controls work allocation
    /// only. Every visited build still has to pass the exact bounds.
    pub fn needs_intervals(&self) -> bool {
        let starting = Panel::new(false);
        self.has_ceiling() || !self.intersects(&starting, &starting)
    }

    /// Only the damage-search minimum uses convertible mastery. The panel
    /// slider and its upper limit both refer to total reaction mastery.
    pub fn intersects(&self, low: &Panel, high: &Panel) -> bool {
        use Stat::*;
        let critical = high[CriticalRate].clamp(0., 1.);
        let mastery = high[ElementalMastery];
        self.hp_min.is_none_or(|n| high[HP] >= n)
            && self.atk_min.is_none_or(|n| high[ATK] >= n)
            && self.def_min.is_none_or(|n| high[DEF] >= n)
            && self.recharge_min.is_none_or(|n| high[Recharge] >= n)
            && self.crit_min.is_none_or(|n| critical >= n)
            && self.crit_dmg_min.is_none_or(|n| high[CriticalDamage] >= n)
            && self.em_min.is_none_or(|n| mastery >= n)
            && self.panel_max.as_ref().is_none_or(|maxima| {
                maxima
                    .iter()
                    .all(|(&metric, max)| max.is_none_or(|n| metric.read(low) <= n))
            })
    }
}
