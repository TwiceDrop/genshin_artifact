//! Legal five-star histories for dynamic scoring. The four raw tiers come
//! from the numerical affix data credited in THIRD_PARTY_NOTICES.md.
//! Keep the equipped floating-point value for actual damage, even if its
//! display witness rounds to a slightly different number.
use crate::{
    input::{Artifact, Roll, Slot},
    Failure, Result,
};
use serde::Serialize;

const ROLLS: [(&str, [f64; 4]); 10] = [
    ("HPFixed", [209.13, 239., 268.88, 298.75]),
    ("ATKFixed", [13.62, 15.56, 17.51, 19.45]),
    ("DEFFixed", [16.2, 18.52, 20.83, 23.15]),
    ("HPPercentage", [0.0408, 0.0466, 0.0525, 0.0583]),
    ("ATKPercentage", [0.0408, 0.0466, 0.0525, 0.0583]),
    ("DEFPercentage", [0.051, 0.0583, 0.0656, 0.0729]),
    ("ElementalMastery", [16.32, 18.65, 20.98, 23.31]),
    ("Recharge", [0.0453, 0.0518, 0.0583, 0.0648]),
    ("CriticalRate", [0.0272, 0.0311, 0.035, 0.0389]),
    ("CriticalDamage", [0.0544, 0.0622, 0.0699, 0.0777]),
];

fn mains(slot: Slot) -> &'static [(&'static str, f64)] {
    match slot {
        Slot::Flower => &[("HPFixed", 4780.)],
        Slot::Feather => &[("ATKFixed", 311.)],
        Slot::Sand => &[
            ("ATKPercentage", 0.466),
            ("HPPercentage", 0.466),
            ("DEFPercentage", 0.583),
            ("ElementalMastery", 187.),
            ("Recharge", 0.518),
        ],
        Slot::Goblet => &[
            ("ATKPercentage", 0.466),
            ("HPPercentage", 0.466),
            ("DEFPercentage", 0.583),
            ("ElementalMastery", 187.),
            ("PyroBonus", 0.466),
            ("HydroBonus", 0.466),
            ("CryoBonus", 0.466),
            ("ElectroBonus", 0.466),
            ("AnemoBonus", 0.466),
            ("GeoBonus", 0.466),
            ("DendroBonus", 0.466),
            ("PhysicalBonus", 0.583),
        ],
        Slot::Head => &[
            ("ATKPercentage", 0.466),
            ("HPPercentage", 0.466),
            ("DEFPercentage", 0.583),
            ("ElementalMastery", 187.),
            ("CriticalRate", 0.311),
            ("CriticalDamage", 0.622),
            ("HealingBonus", 0.359),
        ],
    }
}

fn displayed(key: &str, amount: f64) -> f64 {
    let factor = if matches!(
        key,
        "HPFixed" | "ATKFixed" | "DEFFixed" | "ElementalMastery"
    ) {
        1.
    } else {
        1000.
    };
    let scaled = amount * factor;
    (scaled + 8. * f64::EPSILON * scaled.abs()).round() / factor
}
fn same_raw(amount: f64, total: f64) -> bool {
    (amount - total).abs() <= 8. * (f32::EPSILON as f64) * total.abs()
}

#[derive(Clone, Debug, Serialize)]
struct Line {
    key: &'static str,
    tiers: Vec<usize>,
}
impl Line {
    fn stat(&self) -> Roll {
        let tier_values = ROLLS
            .iter()
            .find(|x| x.0 == self.key)
            .expect("bound substat")
            .1;
        let total = self.tiers.iter().map(|&t| tier_values[t]).sum();
        (self.key.into(), displayed(self.key, total))
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct History {
    slot: Slot,
    pub set_name: String,
    main_stat: Roll,
    initial: usize,
    lines: [Line; 4],
}

fn witnesses(key: &'static str, tiers: [f64; 4], value: f64) -> Vec<Line> {
    struct Matches {
        key: &'static str,
        tiers: [f64; 4],
        value: f64,
        shown: Vec<Line>,
        raw: Vec<Line>,
    }
    impl Matches {
        fn walk(&mut self, steps: &mut Vec<usize>, start: usize, total: f64) {
            if !steps.is_empty() {
                let list = if displayed(self.key, total) == displayed(self.key, self.value) {
                    Some(&mut self.shown)
                } else if same_raw(self.value, total) {
                    Some(&mut self.raw)
                } else {
                    None
                };
                if let Some(items) = list {
                    if !items.iter().any(|x| x.tiers.len() == steps.len()) {
                        items.push(Line {
                            key: self.key,
                            tiers: steps.clone(),
                        });
                    }
                }
            }
            if steps.len() == 6 {
                return;
            }
            for tier in start..4 {
                steps.push(tier);
                self.walk(steps, tier, total + self.tiers[tier]);
                steps.pop();
            }
        }
    }
    let mut m = Matches {
        key,
        tiers,
        value,
        shown: vec![],
        raw: vec![],
    };
    m.walk(&mut Vec::new(), 0, 0.);
    for candidate in m.raw {
        if !m
            .shown
            .iter()
            .any(|x| x.tiers.len() == candidate.tiers.len())
        {
            m.shown.push(candidate);
        }
    }
    m.shown
}

impl History {
    pub fn infer(artifact: &Artifact) -> Result<Self> {
        let error =
            |reason: &str| Failure::new("input", format!("artifacts.{:?}", artifact.slot), reason);
        if artifact.star != 5 || artifact.level != 20 || artifact.sub_stats.len() != 4 {
            return Err(error("动态评分需要五星 +20 且四副词条的装备"));
        }
        if !mains(artifact.slot)
            .iter()
            .any(|&(key, v)| key == artifact.main_stat.0 && same_raw(artifact.main_stat.1, v))
        {
            return Err(error("主词条不符合五星 +20 规则"));
        }
        let mut choices = vec![];
        for (i, (stat, value)) in artifact.sub_stats.iter().enumerate() {
            let &(key, tiers) = ROLLS
                .iter()
                .find(|x| x.0 == stat)
                .ok_or_else(|| error("副词条无效"))?;
            if key == artifact.main_stat.0 || artifact.sub_stats[..i].iter().any(|x| x.0 == key) {
                return Err(error("副词条重复、无效或与主词条冲突"));
            }
            choices.push(witnesses(key, tiers, *value));
        }
        fn choose(left: &[Vec<Line>], count: usize, out: &mut Vec<Line>) -> Option<usize> {
            let Some((options, rest)) = left.split_first() else {
                return matches!(count, 8 | 9).then_some(count);
            };
            for line in options {
                let n = count + line.tiers.len();
                if n > 9 {
                    continue;
                }
                out.push(line.clone());
                if let Some(total) = choose(rest, n, out) {
                    return Some(total);
                }
                out.pop();
            }
            None
        }
        let mut lines = vec![];
        let count = choose(&choices, 0, &mut lines)
            .ok_or_else(|| error("副词条数值无法由 8／9 次合法档位贡献生成"))?;
        Ok(History {
            slot: artifact.slot,
            set_name: artifact.set_name.clone(),
            main_stat: artifact.main_stat.clone(),
            initial: count - 5,
            lines: lines.try_into().expect("four distinct stats"),
        })
    }

    pub fn seed(item: &Artifact, offset: usize, initial: usize) -> Self {
        let allowed: Vec<_> = ROLLS.iter().filter(|s| s.0 != item.main_stat.0).collect();
        let lines = std::array::from_fn(|i| Line {
            key: allowed[(offset + i) % allowed.len()].0,
            tiers: vec![3; if i == offset % 4 { initial + 2 } else { 1 }],
        });
        Self {
            slot: item.slot,
            set_name: item.set_name.clone(),
            main_stat: item.main_stat.clone(),
            lines,
            initial,
        }
    }

    pub fn build(&self, index: usize) -> Artifact {
        Artifact {
            id: index as u64 + 1,
            slot: self.slot,
            level: 20,
            star: 5,
            set_name: self.set_name.clone(),
            main_stat: self.main_stat.clone(),
            sub_stats: self.lines.iter().map(Line::stat).collect(),
        }
    }

    // Walk in a fixed order so that tied legal candidates reproduce the
    // same witness even if their line ordering or initial count differs.
    pub fn visit_neighbors(
        &self,
        change_main: bool,
        mut visit: impl FnMut(Self) -> Result<()>,
    ) -> Result<()> {
        let keys = self.lines.each_ref().map(|s| s.key);
        for i in 0..4 {
            for (key, _) in ROLLS {
                if keys.contains(&key) || key == self.main_stat.0 {
                    continue;
                }
                let mut next = self.clone();
                next.lines[i].key = key;
                visit(next)?;
            }
            let tiers = &self.lines[i].tiers;
            for (j, &old) in tiers.iter().enumerate() {
                for t in 0..4 {
                    if t == old {
                        continue;
                    }
                    let mut next = self.clone();
                    next.lines[i].tiers[j] = t;
                    visit(next)?;
                }
            }
            let unique = || {
                tiers
                    .iter()
                    .enumerate()
                    .filter(|(j, t)| !tiers[..*j].contains(t))
            };
            if tiers.len() > 1 {
                for k in 0..4 {
                    if i == k {
                        continue;
                    }
                    for (j, &t) in unique() {
                        let mut next = self.clone();
                        next.lines[i].tiers.remove(j);
                        next.lines[k].tiers.push(t);
                        visit(next)?;
                    }
                }
            }
            if self.initial == 3 {
                for t in 0..4 {
                    let mut next = self.clone();
                    next.initial = 4;
                    next.lines[i].tiers.push(t);
                    visit(next)?;
                }
            } else if tiers.len() > 1 {
                for (j, _) in unique() {
                    let mut next = self.clone();
                    next.initial = 3;
                    next.lines[i].tiers.remove(j);
                    visit(next)?;
                }
            }
        }
        if change_main {
            for &(name, value) in mains(self.slot) {
                if self.main_stat.0 == name {
                    continue;
                }
                let mut next = self.clone();
                next.main_stat = (name.into(), value);
                if let Some(pos) = keys.iter().position(|&key| key == name) {
                    for (key, _) in ROLLS {
                        if keys.contains(&key) || key == name {
                            continue;
                        }
                        next.lines[pos].key = key;
                        visit(next.clone())?;
                    }
                } else {
                    visit(next)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rounding_and_legal_neighbors() {
        assert_eq!(displayed("CriticalRate", 0.0272 + 0.0272 + 0.0311), 0.086);
        assert_eq!(displayed("CriticalDamage", 0.0777 * 6.), 0.466);
        for slot in [
            Slot::Flower,
            Slot::Feather,
            Slot::Sand,
            Slot::Goblet,
            Slot::Head,
        ] {
            for &(key, value) in mains(slot) {
                let a = Artifact {
                    id: 1,
                    slot,
                    set_name: "GladiatorsFinale".into(),
                    star: 5,
                    level: 20,
                    main_stat: (key.into(), value),
                    sub_stats: vec![],
                };
                for initial in [3, 4] {
                    let item = History::seed(&a, 2, initial);
                    item.visit_neighbors(true, |next| {
                        let result = next.build(0);
                        History::infer(&result)?;
                        assert_eq!(
                            next.lines.iter().map(|l| l.tiers.len()).sum::<usize>(),
                            next.initial + 5
                        );
                        Ok(())
                    })
                    .unwrap();
                }
            }
        }
    }
}
