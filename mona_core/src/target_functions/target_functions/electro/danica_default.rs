use crate::artifacts::effect_config::ArtifactEffectConfig;
use crate::artifacts::Artifact;
use crate::attribute::{Attribute, AttributeName, SimpleAttributeGraph2};
use crate::character::character_common_data::CharacterCommonData;
use crate::character::characters::Danica;
use crate::character::prelude::CharacterTrait;
use crate::character::skill_config::CharacterSkillConfig;
use crate::character::{Character, CharacterName};
use crate::common::i18n::locale;
use crate::damage::{DamageContext, SimpleDamageBuilder};
use crate::enemies::Enemy;
use crate::target_functions::target_function::TargetFunctionMetaTrait;
use crate::target_functions::target_function_meta::{
    TargetFunctionFor, TargetFunctionMeta, TargetFunctionMetaImage,
};
use crate::target_functions::target_function_opt_config::TargetFunctionOptConfig;
use crate::target_functions::{TargetFunction, TargetFunctionConfig, TargetFunctionName};
use crate::team::TeamQuantization;
use crate::weapon::weapon_common_data::WeaponCommonData;
use crate::weapon::Weapon;

pub struct DanicaDefaultTargetFunction;

impl TargetFunction for DanicaDefaultTargetFunction {
    fn get_target_function_opt_config(&self) -> TargetFunctionOptConfig {
        unimplemented!()
    }

    fn get_default_artifact_config(&self, team_config: &TeamQuantization) -> ArtifactEffectConfig {
        Default::default()
    }

    fn target(
        &self,
        attribute: &SimpleAttributeGraph2,
        character: &Character<SimpleAttributeGraph2>,
        weapon: &Weapon<SimpleAttributeGraph2>,
        artifacts: &[&Artifact],
        enemy: &Enemy,
    ) -> f64 {
        let context = DamageContext {
            character_common_data: &character.common_data,
            enemy,
            attribute,
        };

        type S = <Danica as CharacterTrait>::DamageEnumType;
        let skill = match attribute.get_value(AttributeName::DanicaForm) as usize {
            1 => S::Guard,
            2 => S::Clean,
            _ if attribute.get_value(AttributeName::DanicaRadiance) > 0.0 => S::BurstFirstStar,
            _ => S::Skill,
        };
        Danica::damage::<SimpleDamageBuilder>(
            &context,
            skill,
            &CharacterSkillConfig::NoConfig,
            None,
        ).normal.expectation
    }
}

impl TargetFunctionMetaTrait for DanicaDefaultTargetFunction {
    #[cfg(not(target_family = "wasm"))]
    const META_DATA: TargetFunctionMeta = TargetFunctionMeta {
        name: TargetFunctionName::DanicaDefault,
        name_locale: locale!(
            zh_cn: "达妮卡·侍者形态",
            en: "Danica · Servant Form"
        ),
        description: locale!(
            zh_cn: "御前护卫计算护持之志，清扫者计算荡除之志。无侍者形态时，开启辉映计算净世卫仪第一段追加星超导，关闭辉映计算涤尘准锚的起手雷伤。",
            en: "Guard uses the Guard special skill and Sweeper uses the Clean special skill. With no form, Radiance selects the extra Stellar Superconduct hit of the first Burst strike. Without Radiance, the target is the opening Electro hit of the Elemental Skill."
        ),
        tags: "",
        four: TargetFunctionFor::SomeWho(CharacterName::Danica),
        image: TargetFunctionMetaImage::Avatar,
    };

    fn create(
        character: &CharacterCommonData,
        weapon: &WeaponCommonData,
        config: &TargetFunctionConfig,
    ) -> Box<dyn TargetFunction> {
        Box::new(DanicaDefaultTargetFunction)
    }
}
