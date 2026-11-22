use super::anastasya_data::*;
use crate::attribute::{Attribute, AttributeCommon, AttributeName::*};
use crate::character::character_common_data::CharacterCommonData;
use crate::character::character_sub_stat::CharacterSubStatFamily;
use crate::character::macros::damage_enum;
use crate::character::skill_config::CharacterSkillConfig;
use crate::character::traits::{CharacterSkillMap, CharacterTrait};
use crate::character::{CharacterConfig, CharacterName, CharacterStaticData};
use crate::common::i18n::locale;
use crate::common::{ChangeAttribute, Element, SkillType, WeaponType};
use crate::damage::{
    attack_stellar::AttackStellarHit, damage_builder::DamageBuilder, DamageContext,
};
use crate::target_functions::TargetFunction;
use crate::team::TeamQuantization;
use crate::weapon::weapon_common_data::WeaponCommonData;

damage_enum!(AnastasyaDamageEnum Normal1 Normal2 Normal3 Normal4 Normal5 Aimed Charged Plunge LowPlunge HighPlunge Tap Hold Crown CrownFinal Lance1 Lance2 Lance3 Lance4 Lance5 LanceFinal1 LanceFinal2 LanceFinal3 LanceFinal4 LanceFinal5 MercyBurst CrownExtra Return GloryBurst JudgmentSlash Judgment1 Judgment2 Judgment3 EncoreReturn EncoreJudgment);
pub struct Anastasya;
impl CharacterTrait for Anastasya {
    const STATIC_DATA: CharacterStaticData = CharacterStaticData {
        name: CharacterName::Anastasya,
        internal_name: "Anastasya",
        element: Element::Cryo,
        weapon_type: WeaponType::Bow,
        star: 5,
        hp: [
            991, 2572, 3422, 5120, 5724, 6586, 7391, 8262, 8866, 9744, 10348, 11236, 11840, 12736,
            13641,
        ],
        atk: [
            28, 72, 96, 143, 160, 184, 207, 231, 248, 273, 290, 314, 331, 356, 437,
        ],
        def: [
            61, 157, 209, 313, 350, 403, 452, 505, 542, 596, 633, 687, 724, 779, 834,
        ],
        sub_stat: CharacterSubStatFamily::CriticalDamage384,
        name_locale: locale!(zh_cn:"安娜丝塔夏",en:"Anastasya"),
        skill_name1: locale!(zh_cn:"长冬破晓",en:"长冬破晓"),
        skill_name2: locale!(zh_cn:"极星圣裁",en:"极星圣裁"),
        skill_name3: locale!(zh_cn:"致新世界",en:"致新世界"),
    };
    type SkillType = ();
    const SKILL: () = ();
    type DamageEnumType = AnastasyaDamageEnum;
    type RoleEnum = ();
    #[cfg(not(target_family = "wasm"))]
    const SKILL_MAP: CharacterSkillMap = CharacterSkillMap {
        skill1: None,
        skill2: None,
        skill3: None,
    };
    fn get_target_function_by_role(
        _: usize,
        _: &TeamQuantization,
        _: &CharacterCommonData,
        _: &WeaponCommonData,
    ) -> Box<dyn TargetFunction> {
        Box::new(crate::target_functions::target_functions::AnastasyaDefaultTargetFunction)
    }
    fn new_effect<A: Attribute>(
        c: &CharacterCommonData,
        config: &CharacterConfig,
    ) -> Option<Box<dyn ChangeAttribute<A>>> {
        if let CharacterConfig::Anastasya {
            protection,
            radiance,
            honors,
            burst_active,
            c2_tap,
            c2_hold,
            c6_active,
        } = config
        {
            Some(Box::new(RoyalProtection {
                protection: *protection,
                radiance: *radiance,
                honors: if c.has_talent1 { *honors } else { 0.0 },
                burst: *burst_active,
                c2_tap: c.constellation >= 2 && *c2_tap,
                c2_hold: c.constellation >= 2 && *c2_hold,
                c6: c.constellation >= 6 && *c6_active,
                constellation: c.constellation,
            }))
        } else {
            None
        }
    }

    fn damage_internal<D: DamageBuilder>(
        ctx: &DamageContext<'_, D::AttributeType>,
        index: usize,
        _: &CharacterSkillConfig,
        _: Option<Element>,
    ) -> D::Result {
        let c = ctx.character_common_data;
        let a = ctx.attribute;
        let (na, e, q) = c.get_3_skill();
        let mut b = D::new();
        let glory = a.get_value(AnastasyaProtection) == 2.0;
        let radiance = a.get_value(AnastasyaRadiance) as usize;
        let swirl = radiance == 2;
        let burst = a.get_value(AnastasyaBurst) > 0.0;
        let c2_tap = a.get_value(AnastasyaC2) > 0.0;
        let c2_hold = a.get_value(AnastasyaC2Hold) > 0.0;
        let c6 = a.get_value(AnastasyaC6) > 0.0;
        let (kind, element, ratio) = match index {
            0..=4 => (SkillType::NormalAttack, Element::Physical, S1[na][index]),
            5..=6 => (
                SkillType::ChargedAttack,
                if index == 6 {
                    Element::Cryo
                } else {
                    Element::Physical
                },
                S1[na][index],
            ),
            7..=9 => (
                if index == 7 {
                    SkillType::PlungingAttackInAction
                } else {
                    SkillType::PlungingAttackOnGround
                },
                Element::Physical,
                S1[na][index],
            ),
            10..=11 => (SkillType::ElementalSkill, Element::Cryo, S2[e][index - 10]),
            12..=13 => (
                SkillType::ElementalSkill,
                Element::Cryo,
                if index == 13 && radiance != 0 {
                    S2[e][if swirl { 4 } else { 3 }]
                } else {
                    S2[e][2]
                },
            ),
            14..=18 => (SkillType::NormalAttack, Element::Cryo, S2[e][index - 9]),
            19..=23 => (
                SkillType::NormalAttack,
                Element::Cryo,
                if radiance == 0 {
                    S2[e][index - 14]
                } else {
                    S2[e][10 + (index - 19) * 2 + swirl as usize]
                },
            ),
            24 => (SkillType::ElementalBurst, Element::Cryo, S3[q][0]),
            25..=27 => (
                if index == 26 {
                    SkillType::ElementalSkill
                } else {
                    SkillType::ElementalBurst
                },
                Element::Cryo,
                S3[q][2 + (index - 25) * 2 + swirl as usize],
            ),
            28 => (SkillType::ElementalSkill, Element::Cryo, S3[q][8]),
            29..=31 => (
                SkillType::ElementalSkill,
                Element::Cryo,
                S3[q][9 + (index - 29) * 2 + swirl as usize],
            ),
            32..=33 => (
                SkillType::ElementalSkill,
                Element::Cryo,
                S3[q][if index == 32 { 4 } else { 13 } + swirl as usize],
            ),
            _ => unreachable!(),
        };
        let active = match index {
            12 | 13 => a.get_value(AnastasyaProtection) == 1.0,
            14..=23 | 27..=31 => glory,
            24 | 26 => !glory,
            25 => !glory && burst,
            32 => !glory && c6,
            33 => glory && c6,
            0..=6 => !glory,
            _ => true,
        };
        if !active {
            return b.damage(
                &D::AttributeType::default(),
                ctx.enemy,
                element,
                kind,
                c.level,
                None,
            );
        }
        let mut factor =
            if c2_hold && (kind == SkillType::NormalAttack || matches!(index, 27..=31 | 33)) {
                1.25
            } else {
                1.0
            };
        if index == 32 {
            factor *= 2.0
        } else if index == 33 {
            factor *= 2.5
        }
        if Self::is_stellar(index, radiance) {
            let hit = AttackStellarHit {
                element,
                swirl,
                ratio,
                independent: factor,
                base_bonus: (a.get_atk() * 0.00007).min(0.14),
                bonus: if !glory && burst { S3[q][1] } else { 0.0 },
                flat: 0.0,
                crit_rate: 0.0,
                crit_damage: if c2_tap { 0.5 } else { 0.0 },
                elevation: (if c.constellation >= 2 { 0.05 } else { 0.0 })
                    + (if c6 {
                        if glory {
                            0.20
                        } else {
                            0.10
                        }
                    } else {
                        0.0
                    }),
                coefficient: if swirl && c.has_talent2 { 1.1 } else { 1.0 },
            };
            b.add_atk_ratio("技能倍率", ratio);
            return b.attack_stellar(a, ctx.enemy, &hit, c.level, kind);
        }
        b.add_atk_ratio("技能倍率", ratio * factor);
        b.damage(a, ctx.enemy, element, kind, c.level, None)
    }
}
impl Anastasya {
    pub fn is_stellar(index: usize, radiance: usize) -> bool {
        matches!(index,25..=27|29..=33) || radiance != 0 && matches!(index, 13 | 19..=23)
    }
}
struct RoyalProtection {
    protection: usize,
    radiance: usize,
    honors: f64,
    burst: bool,
    c2_tap: bool,
    c2_hold: bool,
    c6: bool,
    constellation: i32,
}
impl<A: Attribute> ChangeAttribute<A> for RoyalProtection {
    fn change_attribute(&self, a: &mut A) {
        a.set_value_by(AnastasyaProtection, "加护", self.protection as f64);
        a.set_value_by(AnastasyaRadiance, "辉映", self.radiance as f64);
        a.set_value_by(AnastasyaBurst, "元素爆发", self.burst as u8 as f64);
        a.set_value_by(AnastasyaC2, "二命·慈爱", self.c2_tap as u8 as f64);
        a.set_value_by(AnastasyaC2Hold, "二命·荣耀", self.c2_hold as u8 as f64);
        a.set_value_by(AnastasyaC6, "六命", self.c6 as u8 as f64);
        let honors = self.honors * if self.constellation >= 4 { 1.3 } else { 1.0 };
        a.set_value_by(CriticalDamageBase, "荣勋", honors * 0.12);
        if self.constellation >= 1 {
            a.add_atk_percentage("荣勋", honors * 0.15);
        }
    }
}
