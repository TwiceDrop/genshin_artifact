//! Weight rules for the pinned miao-plugin templates (MIT).
//! See src/algorithms/artifact-score/vendor/LICENSE.miao and THIRD_PARTY_NOTICES.md.
//! Slot numbers on the wire are zero-based. Panel percentages are in points.
use super::{Profile, Stat, Stat::*};
use serde::Deserialize;
use std::collections::BTreeMap;

type Weights = BTreeMap<Stat, f64>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rule {
    name: String,
    cons: u8,
    weapon: String,
    refinement: f64,
    energy_weapon: bool,
    attrs: Weights,
    sets: Vec<String>,
    mains: Vec<(usize, Stat)>,
}

impl Profile {
    pub(super) fn resolve(&self) -> (Self, Option<String>) {
        let mut profile = Profile {
            weights: self.weights.clone(),
            base: self.base,
            element: self.element,
            all_elements: self.all_elements,
            rule: None,
        };
        let title = self.rule.as_ref().map(|rule| rule.apply(&mut profile));
        (profile, title)
    }
}

fn value(weights: &Weights, stat: Stat) -> f64 {
    weights.get(&stat).copied().unwrap_or(0.)
}

impl Rule {
    fn wears(&self, name: &str) -> bool {
        self.sets
            .iter()
            .any(|set| set == name || name.strip_suffix('4') == Some(set.as_str()))
    }

    fn apply(&self, profile: &mut Profile) -> String {
        let mut selection = Selection {
            weights: &mut profile.weights,
            labels: Vec::new(),
        };
        if let Some(title) = self.character(profile.element, &mut selection) {
            return title.to_string();
        }
        // The two named builds are final even when a weapon would otherwise
        // adjust their weights. Their original labels are concatenated.
        if !selection.labels.is_empty() && matches!(self.name.as_str(), "芭芭拉" | "钟离") {
            return format!("{}-{}", self.name, selection.labels.concat());
        }
        self.equipment(selection.weights, &mut selection.labels);
        let label = if selection.labels.is_empty() {
            "通用".to_owned()
        } else {
            selection.labels.join("|")
        };
        format!("{}-{label}", self.name)
    }

    fn equipment(&self, weights: &mut Weights, labels: &mut Vec<&'static str>) {
        let tune = match self.weapon.as_str() {
            "磐岩结绿" => Some((Hp, 15., 30., "绿剑")),
            "猎人之径" => Some((Mastery, 10., 20., "猎人之径")),
            "薙草之稻光" => Some((Recharge, 10., 20., "薙刀")),
            "护摩之杖" => Some((Hp, 10., 18., "护摩")),
            _ => None,
        };
        if let Some((key, low, high, label)) = tune {
            let current = value(weights, key);
            if value(weights, Atk) > 0. && current < 100. {
                let adjusted = current + low + (high - low) * (self.refinement - 1.) / 4.;
                weights.insert(key, adjusted.round().min(100.));
                labels.push(label);
            }
        }
        if self.wears("绝缘4") {
            let cap = [Atk, Hp, Def, Mastery]
                .map(|key| value(weights, key))
                .into_iter()
                .fold(0., f64::max);
            let recharge = value(weights, Recharge);
            if recharge < cap {
                weights.insert(Recharge, (recharge + 75.).round().min(cap));
                labels.push("绝缘4");
            }
        }
        if matches!(
            self.weapon.as_str(),
            "西风长枪" | "西风大剑" | "西风剑" | "西风猎弓" | "西风秘典"
        ) && value(weights, Cpct) < 100.
        {
            weights.insert(Cpct, 100.);
            labels.push("西风");
        }
    }
}

// Character-specific changes are applied in order. A fixed template ends
// selection before the shared weapon and four-piece adjustments.
struct Selection<'a> {
    weights: &'a mut Weights,
    labels: Vec<&'static str>,
}

impl Selection<'_> {
    fn set(&mut self, values: &[(Stat, u8)]) {
        self.weights
            .extend(values.iter().map(|&(key, n)| (key, f64::from(n))));
    }

    fn add(&mut self, label: &'static str, values: &[(Stat, u8)]) {
        self.labels.push(label);
        self.set(values);
    }

    fn less_recharge(&mut self, label: &'static str, reduction: f64) {
        self.labels.push(label);
        if let Some(recharge) = self.weights.get_mut(&Recharge) {
            *recharge -= reduction;
        }
    }
}

impl Rule {
    fn main(&self, pos: usize) -> Option<Stat> {
        self.mains
            .iter()
            .rev()
            .find_map(|&(slot, stat)| (slot == pos).then_some(stat))
    }

    fn character(
        &self,
        element: Option<Stat>,
        selection: &mut Selection<'_>,
    ) -> Option<&'static str> {
        let s = selection;
        let name = self.name.as_str();
        let weapon = self.weapon.as_str();
        let cons = self.cons;
        let crit = value(&self.attrs, Cpct) * 2. + value(&self.attrs, Cdmg);
        let mastery = value(&self.attrs, Mastery);
        let recharge = value(&self.attrs, Recharge);
        match name {
            "旅行者" => {
                s.weights.clear();
                s.set(&[
                    (Atk, 75),
                    (Cpct, 100),
                    (Cdmg, 100),
                    (Mastery, 75),
                    (Dmg, 100),
                    (Recharge, 55),
                ]);
                let title = match element {
                    Some(Anemo) => "风主",
                    Some(Geo) => {
                        s.set(&[(Mastery, 0)]);
                        "岩主"
                    }
                    Some(Electro) => {
                        s.set(&[(Recharge, 75)]);
                        "雷主"
                    }
                    Some(Dendro) => "草主",
                    Some(Hydro) => {
                        s.set(&[(Hp, 75)]);
                        "水主"
                    }
                    Some(Pyro) => "火主",
                    Some(Cryo) => {
                        s.set(&[(Dmg, 0)]);
                        "冰主"
                    }
                    _ => "旅行者",
                };
                return Some(title);
            }
            "神里绫人" => {
                s.weights.clear();
                s.set(&[(Cpct, 100), (Cdmg, 100), (Dmg, 100), (Recharge, 30)]);
                if mastery > 120. {
                    s.set(&[(Hp, 45), (Atk, 60), (Mastery, 60)]);
                    return Some("绫人-精通");
                }
                s.set(&[(Hp, 50), (Atk, 75)]);
            }
            "迪希雅" => {
                s.weights.clear();
                if (2..=4).all(|pos| self.main(pos) == Some(Hp))
                    && value(&self.attrs, Hp) > 40000.
                    && crit < 100.
                {
                    s.set(&[(Hp, 100), (Atk, 30), (Cpct, 41), (Cdmg, 41), (Recharge, 30)]);
                    return Some("迪希雅-血牛");
                }
                s.set(&[
                    (Hp, 75),
                    (Atk, 75),
                    (Cpct, 100),
                    (Cdmg, 100),
                    (Dmg, 100),
                    (Recharge, 75),
                ]);
            }
            "五郎" if cons >= 4 && self.main(4) == Some(Heal) => s.add("治疗", &[(Heal, 100)]),
            "茜特菈莉" if cons >= 4 => s.add("高命", &[(Recharge, 75)]),
            "八重神子" | "莱欧斯利" if self.wears("影中沉凝的幻灭4") => {
                s.add("星超导", &[(Atk, 100), (Mastery, 100), (Dmg, 0)])
            }
            "兹白" if weapon == "息燧之笛" => s.add("息燧", &[(Def, 75)]),
            "刻晴" if mastery >= 80. => s.add("精通", &[(Mastery, 75)]),
            "可莉" | "宵宫" | "阿蕾奇诺" | "玛薇卡" if mastery < 50. => {
                s.add(
                    if name == "玛薇卡" {
                        "纯火/超载"
                    } else {
                        "纯火"
                    },
                    &[(Atk, 85), (Mastery, 0)],
                );
            }
            "哥伦比娅" => {
                if weapon == "帷间夜曲" {
                    s.less_recharge("专武", 15.);
                }
                if cons >= 4 {
                    s.less_recharge("高命", 15.);
                }
            }
            "基尼奇" if cons >= 1 => {
                s.add("高命", &[(Atk, 100)]);
                if cons >= 4 {
                    s.set(&[(Recharge, 35)]);
                }
            }
            "夜兰" => {
                if cons >= 1 && !self.wears("绝缘4") {
                    s.add("高命", &[(Recharge, 55)]);
                }
                if mastery > 80. {
                    s.add("精通", &[(Mastery, 75)]);
                }
                if weapon == "若水" {
                    s.add("若水", &[(Hp, 100)]);
                }
            }
            "妮露" if cons == 6 => s.add("满命", &[(Cpct, 100), (Cdmg, 100), (Dmg, 100)]),
            "娜维娅" if cons >= 1 => {
                s.less_recharge("高命", 10.);
                if cons == 6 {
                    s.set(&[(Atk, 100)]);
                }
            }
            "希格雯" if cons == 6 => s.add("满命", &[(Dmg, 100), (Recharge, 100), (Heal, 90)]),
            "杜林" if cons > 0 && self.main(3) == Some(Atk) => {
                s.add("辅助", &[(Atk, 100), (Mastery, 30), (Dmg, 80)])
            }
            "枫原万叶" if cons == 6 => s.add(
                "满命",
                &[
                    (Atk, 75),
                    (Cpct, 100),
                    (Cdmg, 100),
                    (Dmg, 100),
                    (Recharge, 55),
                ],
            ),
            "桑多涅" if cons >= 2 => s.add("高命", &[(Atk, 100)]),
            "梦见月瑞希" => {
                if crit >= 200. || self.wears("血红之证4") {
                    s.add("星扩散", &[(Cpct, 100), (Cdmg, 100), (Recharge, 50)]);
                }
                if cons >= 4 {
                    s.add("高命", &[(Recharge, 30)]);
                }
            }
            "爱可菲" if recharge >= if self.energy_weapon { 220. } else { 200. } => {
                s.add(
                    "纯辅",
                    &[(Atk, 75), (Cpct, 0), (Cdmg, 0), (Dmg, 0), (Recharge, 100)],
                );
                if cons > 1 {
                    s.add("高命", &[(Atk, 100)]);
                }
            }
            "玛拉妮" if cons >= 4 => s.add("高命", &[(Recharge, 30)]),
            "珊瑚宫心海" => {
                if mastery < 50. {
                    s.add("治疗/纯水输出", &[(Mastery, 0)]);
                }
                if (2..=4).any(|pos| self.main(pos) == Some(Mastery)) {
                    s.add("(月)绽放", &[(Mastery, 100)]);
                }
            }
            "瓦雷莎" if cons == 6 => s.add("满命", &[(Recharge, 0)]),
            "甘雨" if self.wears("冰套4") => s.add("永冻", &[(Mastery, 0), (Recharge, 55)]),
            "白术" if cons == 6 => s.add(
                "满命",
                &[
                    (Atk, 75),
                    (Cpct, 100),
                    (Cdmg, 100),
                    (Dmg, 100),
                    (Recharge, 35),
                ],
            ),
            "神里绫华" if mastery > 120. => s.add("精通", &[(Mastery, 75)]),
            "罗莎莉亚" if crit >= 255. => s.add(
                "输出",
                &[
                    (Atk, 75),
                    (Cdmg, 100),
                    (Dmg, 100),
                    (Phy, 80),
                    (Recharge, 30),
                ],
            ),

            "芙宁娜" => {
                if cons >= 4 {
                    s.add("高命", &[(Recharge, 75)]);
                    if cons == 6 {
                        s.set(&[(Mastery, 45)]);
                    }
                }
                let support = match weapon {
                    "西风剑" if recharge >= 250. => Some(("西风纯辅", 0, 100)),
                    "苍古自由之誓" if recharge >= 220. => Some(("苍古纯辅", 0, 0)),
                    "圣显之钥" if recharge >= 220. => Some(("板砖纯辅", 100, 0)),
                    "岩峰巡歌" if recharge >= 220. => Some(("岩峰纯辅", 0, 0)),
                    _ => None,
                };
                if let Some((label, hp, cpct)) = support {
                    s.labels.clear();
                    s.add(
                        label,
                        &[
                            (Hp, hp),
                            (Mastery, 0),
                            (Cpct, cpct),
                            (Cdmg, 0),
                            (Recharge, 100),
                            (Dmg, 0),
                        ],
                    );
                    if weapon == "岩峰巡歌" {
                        s.set(&[(Def, 100)]);
                    }
                }
            }
            "莫娜" if matches!(weapon, "西风秘典" | "讨龙英杰谭") => {
                let favonius = weapon == "西风秘典";
                s.add(
                    if favonius { "西风" } else { "讨龙" },
                    &[
                        (Atk, 0),
                        (Mastery, 0),
                        (Cpct, if favonius { 100 } else { 0 }),
                        (Cdmg, 0),
                        (Recharge, 100),
                        (Dmg, 0),
                    ],
                );
            }
            "菲林斯" if weapon == "血染荒城" => s.less_recharge("专武", 5.),
            "达妮卡" if cons > 0 => s.less_recharge("高配", 50.),
            "行秋" if mastery > 120. => s.add("蒸发", &[(Mastery, 75)]),
            "赛诺" if self.wears("影中沉凝的幻灭4") => {
                s.add("星超导", &[(Mastery, 100), (Dmg, 0), (Recharge, 40)]);
                if weapon == "赤沙之杖" {
                    s.add("专武", &[(Atk, 50)]);
                }
            }
            "那维莱特" if weapon == "万世流涌大典" => s.add("专武", &[(Recharge, 40)]),
            "钟离" => {
                if weapon == "西风长枪" {
                    s.add("西风", &[(Cpct, 100)]);
                }
                if crit > 240. {
                    if mastery > 100. {
                        s.add("月共鸣", &[(Mastery, 100)]);
                    }
                    s.add(
                        "武神",
                        &[
                            (Hp, 80),
                            (Atk, 75),
                            (Cpct, 100),
                            (Cdmg, 100),
                            (Dmg, 100),
                            (Recharge, 30),
                        ],
                    );
                }
            }
            "闲云" => {
                let count = u8::from(weapon == "鹤鸣余音") + u8::from(cons > 0);
                if count > 0 {
                    s.less_recharge("高配", 30. * f64::from(count));
                }
                if cons == 6 {
                    s.add("战斗", &[(Cpct, 100), (Cdmg, 100), (Dmg, 100), (Heal, 95)]);
                }
            }
            "雷电将军" if mastery > 500. => s.add(
                "精通",
                &[
                    (Atk, 50),
                    (Cpct, 50),
                    (Cdmg, 50),
                    (Mastery, 100),
                    (Dmg, 50),
                    (Recharge, 50),
                ],
            ),
            _ => {}
        }
        if crit >= 240. {
            self.offensive(s, mastery);
        }
        if name == "申鹤" && cons > 0 {
            s.add("高命", &[(Recharge, 75)]);
        }
        None
    }

    // These templates use a shared 240-point threshold. Keep their
    // changes separate from character rules with different thresholds.
    fn offensive(&self, s: &mut Selection<'_>, mastery: f64) {
        let (label, changes): (&'static str, &[(Stat, u8)]) = match self.name.as_str() {
            "七七" => ("输出", &[(Dmg, 100), (Phy, 95)]),
            "丽莎" => (
                "输出",
                &[(Atk, 75), (Mastery, 30), (Dmg, 100), (Recharge, 75)],
            ),
            "久岐忍" | "塔利雅" | "夏沃蕾" => ("输出", &[(Atk, 75), (Dmg, 100)]),
            "云堇" if matches!(self.main(4), Some(Cpct | Cdmg | Def)) => {
                ("输出", &[(Atk, 75), (Def, 100), (Dmg, 100), (Recharge, 75)])
            }
            "五郎" => ("输出", &[(Atk, 75), (Def, 100), (Dmg, 100), (Recharge, 55)]),
            "伊安珊" | "布伦妮" | "阿罗夏" | "申鹤" => ("输出", &[(Dmg, 100)]),
            "伊法" => ("直伤", &[(Dmg, 100)]),
            "凯亚" => (
                "输出",
                &[(Atk, 75), (Mastery, 75), (Dmg, 100), (Recharge, 30)],
            ),
            "北斗" => ("输出", &[(Hp, 0), (Atk, 75), (Mastery, 45), (Dmg, 100)]),
            "坎蒂丝" | "多莉" | "托马" | "柯莱" => (
                "输出",
                &[(Atk, 75), (Mastery, 75), (Dmg, 100), (Recharge, 75)],
            ),
            "夏洛蒂" => ("输出", &[(Atk, 85), (Dmg, 100)]),
            "希诺宁" => ("战斗", &[(Recharge, 55), (Heal, 70)]),
            "早柚" => (
                "输出",
                &[(Atk, 75), (Mastery, 100), (Dmg, 100), (Recharge, 55)],
            ),
            "爱诺" => (
                "输出",
                &[(Atk, 75), (Mastery, 75), (Dmg, 100), (Recharge, 40)],
            ),
            "班尼特" => ("输出", &[(Atk, 100), (Dmg, 100), (Recharge, 75)]),
            "琳妮特" | "瑶瑶" | "砂糖" => ("输出", &[(Atk, 75), (Dmg, 100), (Recharge, 75)]),
            "琴" => ("输出", &[(Dmg, 100), (Recharge, 75)]),
            "米卡" => ("输出", &[(Atk, 75), (Phy, 100), (Dmg, 100), (Recharge, 55)]),
            "绮良良" => ("战斗", &[(Hp, 50), (Atk, 75), (Dmg, 100), (Recharge, 30)]),
            "芭芭拉" => (
                "暴力",
                &[
                    (Hp, 50),
                    (Atk, 75),
                    (Mastery, 75),
                    (Dmg, 100),
                    (Recharge, 30),
                    (Heal, 50),
                ],
            ),
            "茜特菈莉" => ("战斗", &[(Atk, 80), (Dmg, 100)]),
            "莱依拉" => ("输出", &[(Atk, 75), (Dmg, 100), (Recharge, 35)]),
            "菈乌玛" => ("战斗", &[(Atk, 50)]),
            "蓝砚" => ("输出", &[(Mastery, 80), (Dmg, 100)]),
            "诺艾尔"
                if mastery > 80.
                    && !matches!(
                        self.main(3),
                        Some(Dmg | Pyro | Hydro | Cryo | Anemo | Electro | Geo | Dendro)
                    ) =>
            {
                (
                    "月结晶",
                    &[(Atk, 30), (Dmg, 0), (Mastery, 100), (Recharge, 70)],
                )
            }
            "诺艾尔" => ("输出", &[(Atk, 50), (Dmg, 100), (Recharge, 70)]),
            "达妮卡" => ("战斗", &[(Atk, 75), (Mastery, 75)]),
            "迪奥娜" => (
                "输出",
                &[(Atk, 75), (Dmg, 100), (Mastery, 85), (Recharge, 90)],
            ),
            "雅珂达" => ("输出", &[(Mastery, 75), (Dmg, 100)]),
            _ => return,
        };
        s.set(&[(Cpct, 100), (Cdmg, 100)]);
        s.add(label, changes);
    }
}
