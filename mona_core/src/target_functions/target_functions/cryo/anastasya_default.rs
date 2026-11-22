use crate::artifacts::effect_config::ArtifactEffectConfig;
use crate::artifacts::Artifact;
use crate::attribute::{Attribute, AttributeName, SimpleAttributeGraph2};
use crate::character::character_common_data::CharacterCommonData;
use crate::character::characters::Anastasya;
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

pub struct AnastasyaDefaultTargetFunction;

impl TargetFunction for AnastasyaDefaultTargetFunction {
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

        type S = <Anastasya as CharacterTrait>::DamageEnumType;
        let skill = if attribute.get_value(AttributeName::AnastasyaProtection) == 2.0 {
            S::Judgment3
        } else {
            S::Return
        };
        Anastasya::damage::<SimpleDamageBuilder>(
            &context,
            skill,
            &CharacterSkillConfig::NoConfig,
            None,
        ).normal.expectation
    }
}

impl TargetFunctionMetaTrait for AnastasyaDefaultTargetFunction {
    #[cfg(not(target_family = "wasm"))]
    const META_DATA: TargetFunctionMeta = TargetFunctionMeta {
        name: TargetFunctionName::AnastasyaDefault,
        name_locale: locale!(
            zh_cn: "安娜丝塔夏·星烁直伤",
            en: "Anastasya · Direct Stellar Damage"
        ),
        description: locale!(
            zh_cn: "无加护或慈爱时计算凯旋，荣耀时计算裁灭第三段。默认按星超导，辉映·星扩散时按星扩散。",
            en: "Uses Return with no protection or with Mercy, and the third Judgment hit with Glory. Both deal Stellar Superconduct damage, or Stellar Swirl damage during Stellar Swirl Radiance."
        ),
        tags: "",
        four: TargetFunctionFor::SomeWho(CharacterName::Anastasya),
        image: TargetFunctionMetaImage::Avatar,
    };

    fn create(
        character: &CharacterCommonData,
        weapon: &WeaponCommonData,
        config: &TargetFunctionConfig,
    ) -> Box<dyn TargetFunction> {
        Box::new(AnastasyaDefaultTargetFunction)
    }
}
