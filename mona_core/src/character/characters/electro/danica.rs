use super::danica_data::*;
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

damage_enum!(DanicaDamageEnum Normal1 Normal2 Normal3 Normal4 Charged ChargedEnd Plunge LowPlunge HighPlunge Skill Guard Clean Anchor Shield AnchorNormal1 AnchorNormal2 AnchorNormal3 AnchorNormal4 Burst1 BurstFirstStar BurstMiddle Burst5 BurstLastStar OrderedClean);
pub struct Danica;
impl CharacterTrait for Danica {
    const STATIC_DATA: CharacterStaticData = CharacterStaticData {
        name: CharacterName::Danica,
        internal_name: "Danica",
        element: Element::Electro,
        weapon_type: WeaponType::Claymore,
        star: 5,
        hp: [
            1015, 2634, 3504, 5243, 5862, 6744, 7569, 8460, 9079, 9978, 10597, 11507, 12125, 13042,
            13969,
        ],
        atk: [
            26, 68, 91, 136, 152, 174, 196, 219, 235, 258, 274, 298, 314, 337, 413,
        ],
        def: [
            60, 157, 209, 312, 349, 401, 450, 504, 540, 594, 631, 685, 722, 776, 831,
        ],
        sub_stat: CharacterSubStatFamily::ATK288,
        name_locale: locale!(zh_cn:"达妮卡",en:"Danica"),
        skill_name1: locale!(zh_cn:"至洁典律",en:"至洁典律"),
        skill_name2: locale!(zh_cn:"涤尘准锚",en:"涤尘准锚"),
        skill_name3: locale!(zh_cn:"净世卫仪",en:"净世卫仪"),
    };
    type SkillType = ();
    const SKILL: () = ();
    type DamageEnumType = DanicaDamageEnum;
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
        Box::new(crate::target_functions::target_functions::DanicaDefaultTargetFunction)
    }
    fn new_effect<A: Attribute>(
        c: &CharacterCommonData,
        config: &CharacterConfig,
    ) -> Option<Box<dyn ChangeAttribute<A>>> {
        if let CharacterConfig::Danica {
            form,
            radiance,
            anchor,
            ode,
            on_field,
            burst_active,
            cleaning_stacks,
            order,
        } = config
        {
            Some(Box::new(MaidForm {
                form: *form,
                radiance: *radiance,
                anchor: *anchor,
                ode: if c.constellation >= 2 { *ode } else { 0 },
                on_field: *on_field,
                burst: *burst_active && *radiance,
                cleaning_stacks: *cleaning_stacks,
                order: c.constellation >= 2 && *order,
                guard_atk: S3[c.skill3][5],
                guard_cap: S3[c.skill3][6],
                guard_factor: if c.constellation >= 1 { 2.0 } else { 1.0 },
                a1: c.has_talent1,
                a4: c.has_talent2,
            }))
        } else {
            None
        }
    }
    fn damage_internal<D: DamageBuilder>(
        ctx: &DamageContext<'_, D::AttributeType>,
        index: usize,
        _: &CharacterSkillConfig,
        fumo: Option<Element>,
    ) -> D::Result {
        let a = ctx.attribute;
        let c = ctx.character_common_data;
        let (na, e, q) = c.get_3_skill();
        let anchor = a.get_value(DanicaAnchor) > 0.0;
        let form = a.get_value(DanicaForm) as usize;
        let radiant = a.get_value(DanicaRadiance) > 0.0;
        let burst = a.get_value(DanicaBurst) > 0.0;
        let mut b = D::new();
        let enabled = match index {
            0..=8 => form == 0,
            10 | 12 => form == 1,
            11 | 14..=17 => form == 2,
            13 => form == 1 || (form == 2 && c.constellation >= 4),
            19 | 22 => radiant,
            23 => form == 2 && a.get_value(DanicaOrder) > 0.0,
            _ => true,
        };
        if index == 13 {
            if !enabled {
                return b.shield(&D::AttributeType::default(), Element::Electro);
            }
            b.add_atk_ratio("护盾倍率", S2[e][4]);
            b.add_extra_damage("护盾基础吸收", S2[e][5]);
            return b.shield(a, Element::Electro);
        }
        let (kind, element, ratio) = match index {
            0..=3 => (SkillType::NormalAttack, Element::Physical, S1[na][index]),
            4..=5 => (SkillType::ChargedAttack, Element::Physical, S1[na][index]),
            6..=8 => (
                if index == 6 {
                    SkillType::PlungingAttackInAction
                } else {
                    SkillType::PlungingAttackOnGround
                },
                Element::Physical,
                S1[na][index + 2],
            ),
            9..=12 => (
                SkillType::ElementalSkill,
                Element::Electro,
                S2[e][index - 9],
            ),
            14..=17 => (SkillType::NormalAttack, Element::Electro, S2[e][index - 8]),
            18..=22 => (
                SkillType::ElementalBurst,
                Element::Electro,
                S3[q][index - 18],
            ),
            23 => (SkillType::ElementalSkill, Element::Electro, S2[e][2]),
            _ => unreachable!(),
        };
        if !enabled {
            return b.damage(
                &D::AttributeType::default(),
                ctx.enemy,
                element,
                kind,
                c.level,
                None,
            );
        }
        if Self::is_stellar(index) {
            let attack = a.get_atk();
            let stacks = a.get_value(DanicaOde) as usize;
            let clean = matches!(index, 11 | 23);
            let cleaner = form == 2;
            let ode = if stacks == 0 {
                0.0
            } else if cleaner && stacks >= 2 {
                3.5
            } else {
                0.8
            };
            let cap = if c.constellation >= 6 && cleaner && clean {
                (attack / 2000.0).min(1.0)
            } else {
                0.0
            };
            let hit = AttackStellarHit {
                element,
                swirl: false,
                ratio,
                independent: if index == 23 { 1.5 } else { 1.0 },
                base_bonus: (attack * 0.00007).min(0.14),
                bonus: (if c.constellation >= 6 && form == 1 && a.get_value(DanicaOnField) > 0.0 {
                    (attack * 0.0001).min(0.4)
                } else {
                    0.0
                }) + (if burst && cleaner && clean {
                    S3[q][7] * if c.constellation >= 1 { 2.2 } else { 1.0 }
                } else {
                    0.0
                }),
                flat: ode * attack,
                crit_rate: 0.1 * cap,
                crit_damage: cap,
                elevation: if c.constellation >= 6 && anchor {
                    0.15
                } else {
                    0.0
                },
                coefficient: 1.0,
            };
            b.add_atk_ratio("技能倍率", ratio);
            return b.attack_stellar(a, ctx.enemy, &hit, c.level, kind);
        }
        b.add_atk_ratio("技能倍率", ratio);
        b.damage(
            a,
            ctx.enemy,
            element,
            kind,
            c.level,
            if element == Element::Physical {
                fumo
            } else {
                None
            },
        )
    }
}
impl Danica {
    pub fn is_stellar(index: usize) -> bool {
        matches!(index, 10 | 11 | 19 | 22 | 23)
    }
}
struct MaidForm {
    form: usize,
    radiance: bool,
    anchor: bool,
    ode: usize,
    on_field: bool,
    burst: bool,
    cleaning_stacks: usize,
    order: bool,
    guard_atk: f64,
    guard_cap: f64,
    guard_factor: f64,
    a1: bool,
    a4: bool,
}
impl<A: Attribute> ChangeAttribute<A> for MaidForm {
    fn change_attribute(&self, a: &mut A) {
        a.set_value_by(DanicaForm, "侍者形态", self.form as f64);
        a.set_value_by(DanicaRadiance, "辉映", self.radiance as u8 as f64);
        a.set_value_by(DanicaAnchor, "准雷定锚", self.anchor as u8 as f64);
        a.set_value_by(DanicaOde, "祝歌", self.ode as f64);
        a.set_value_by(DanicaBurst, "净世卫仪", self.burst as u8 as f64);
        a.set_value_by(DanicaOnField, "角色位于场上", self.on_field as u8 as f64);
        a.set_value_by(DanicaOrder, "清扫御令", self.order as u8 as f64);
        if self.a1 && self.anchor {
            a.set_value_by(
                ResMinusElectro,
                "古海浪的咏歌",
                if self.radiance { 0.30 } else { 0.15 },
            );
            if self.radiance {
                a.set_value_by(ResMinusCryo, "古海浪的咏歌", 0.30);
            }
        }
        if self.form == 1 && self.burst {
            let ratio = self.guard_atk * self.guard_factor;
            let cap = self.guard_cap * self.guard_factor;
            a.add_edge1(
                ATKExcludingSecondaryConversion,
                ATKFromSecondaryConversion,
                Box::new(move |atk, _| (atk * ratio).min(cap)),
                Box::new(move |grad, atk, _| {
                    (if atk * ratio < cap { grad * ratio } else { 0.0 }, 0.0)
                }),
                "净世卫仪",
            );
        }
        if self.a4 && self.form == 1 {
            a.add_atk_percentage("应是扫除之日", 0.2);
        }
        if self.a4 && self.form == 2 {
            a.set_value_by(
                SpeedNormalAttack,
                "应是扫除之日",
                0.2 * self.cleaning_stacks as f64,
            );
        }
    }
}
