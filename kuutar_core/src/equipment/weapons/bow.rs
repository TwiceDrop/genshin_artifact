use super::*;

pub(super) fn apply(r: &Rule<'_>, e: &mut Effects<'_>) -> Result<()> {
    let k = r.factor();
    match r.name {
        "SkywardHarp" | "TheViridescentHunt" | "SacrificialBow" | "FavoniusWarbow"
        | "RecurveBow" | "Messenger" | "SeasonedHuntersBow" | "HuntersBow" | "Trawler"
        | "SequenceOfSolitude" => (),
        "PolarStar" => {
            e.group(&[BonusElementalSkill, BonusElementalBurst], 0.12 * k);
            e.add(
                ATKPercentage,
                r.table("stack", &[0., 0.1, 0.2, 0.3, 0.48])? * k,
            );
        }
        "ThunderingPulse" => e.add(
            BonusNormalAttack,
            r.table("stack", &[0., 0.12, 0.24, 0.4])? * k,
        ),
        "ElegyOfTheEnd" => {
            e.add(ElementalMastery, 100. * k * r.rate()?);
            e.add(ATKPercentage, 0.20 * k * r.rate()?);
        }
        "AmosBow" => e.group(NORMAL_CHARGED, k * (0.12 + 0.08 * r.stack()?)),
        "AlleyHunter" => e.add(BonusBase, 0.02 * k * r.stack()?),
        "TheStringless" => e.group(&[BonusElementalSkill, BonusElementalBurst], 0.24 * k),
        "Rust" => {
            e.add(BonusNormalAttack, 0.4 * k);
            e.add(BonusChargedAttack, -0.10);
        }
        "Predator" => {
            // The published combat series adds the layer count to 0.1.
            e.group(NORMAL_CHARGED, 0.1 + r.stack()?);
            if r.owner == "Aloy" {
                e.add(ATKFixed, 66.)
            }
        }
        "PrototypeCrescent" => e.add(ATKPercentage, 0.36 * k * r.rate()?),
        "MitternachtsWaltz" => {
            e.add(BonusElementalSkill, 0.2 * k * r.number("rate1")?);
            e.add(BonusNormalAttack, 0.2 * k * r.number("rate2")?);
        }
        "Hamayumi" => {
            let gain = k * (1. + r.rate()?);
            e.add(BonusNormalAttack, 0.16 * gain);
            e.add(BonusChargedAttack, 0.12 * gain);
        }
        "CompoundBow" => e.add(ATKPercentage, 0.04 * k * r.stack()?),
        "WindblumeOde" => e.add(ATKPercentage, 0.16 * k * r.rate()?),
        "SharpshootersOath" => e.add(BonusBase, 0.24 * k * r.rate()?),
        "Slingshot" => e.group(
            NORMAL_CHARGED,
            if r.flag("is_effect")? {
                (0.36 + 0.06 * r.step()) * r.rate()?
            } else {
                -0.1
            },
        ),
        "EbonyBow" => e.add(BonusBase, 0.4 * k * r.rate()?),
        "AquaSimulacra" => {
            if r.flag("is_enemy_around")? {
                e.add(BonusBase, 0.2 * k)
            }
        }
        "FadingTwilight" => e.add(BonusBase, k * r.table("state", &[0.06, 0.10, 0.14])?),
        "HuntersPath" => {
            e.group(ELEMENTS, 0.12 * k);
            e.convert(
                ElementalMastery,
                &[ExtraDmgChargedAttack],
                1.60 * k * r.rate()?,
            );
        }
        "KingsSquire" => e.add(ElementalMastery, (60. + 20. * r.step()) * r.rate()?),
        "IbisPiercer" => e.add(ElementalMastery, 40. * k * r.stack()?),
        "Cloudforged" => e.add(ElementalMastery, 40. * k),
        "TheFirstGreatMagic" => {
            e.add(BonusChargedAttack, 0.16 * k);
            if r.number("diff_count")? > 0. {
                e.add(ATKPercentage, 0.16 * k * r.number("same_count")?.min(3.))
            }
        }
        "ScionOfTheBlazingSun" => e.add(BonusChargedAttack, 0.28 * k * r.rate()?),
        "SongOfStillness" => e.add(BonusBase, 0.16 * k * r.rate()?),
        "SilvershowerHeartstrings" => {
            let count = r.stack()?;
            if count > 0. {
                e.add(
                    HPPercentage,
                    k * (0.12 * count + 0.04 * (count - 2.).max(0.)),
                );
                e.add(CriticalElementalBurst, 0.28 * k);
            }
        }
        "ChainBreaker" => {
            let count = r.number("count")?;
            e.add(ATKPercentage, 0.048 * k * count);
            if count >= 3. {
                e.add(ElementalMastery, 24. * k)
            }
        }
        "FlowerWreathedFeathers" => e.add(BonusChargedAttack, 0.06 * k * r.stack()?),
        "AstralVulturesCrimsonPlumage" => {
            e.add(ATKPercentage, 0.24 * k * r.rate()?);
            let gain = k * r.table("different_count", &[0., 0.20, 0.48])? * r.rate()?;
            e.add(BonusChargedAttack, gain);
            e.add(BonusElementalBurst, 0.5 * gain);
        }
        "RainbowSerpentsRainBow" => e.add(ATKPercentage, 0.28 * k * r.number("uptime")?),
        "SnareHook" => {
            if r.flag("enable")? {
                e.add(
                    ElementalMastery,
                    k * if r.number("moon_state")? == 2. {
                        120.
                    } else {
                        60.
                    },
                )
            }
        }
        "DaybreakChronicles" => {
            let effect = if r.flag("magus")? { 1. + 0.2 * k } else { 1. };
            e.group(
                &[BonusNormalAttack, BonusElementalSkill, BonusElementalBurst],
                0.60 * k * r.rate()? * effect,
            );
        }
        "GoldenFrostboundOath" => e.group(
            &[GeoBonus, EnhanceMoonCrystallize],
            k * (0.4 * r.rate()? + 0.2 * r.number("rate2")?),
        ),
        "JadeVista" => {
            e.add(
                ElementalMastery,
                64. * k * r.number("same_count")? * r.rate()?,
            );
            e.add(
                ATKPercentage,
                0.12 * k * r.number("diff_count")? * r.rate()?,
            );
        }
        "CovenantOfFrostAndSnow" => {
            if r.flag("active")? {
                e.add(ElementalMastery, 120. * k * r.rate()?)
            }
        }
        "BreezeborneRefrain" => e.group(STELLAR, 0.24 * k * r.rate()?),
        "Silverdawn" => {
            if r.flag("silverdawn")? {
                let amount = 0.4 + 0.12 * r.step();
                e.add(ATKPercentage, amount);
                e.group(STELLAR_CD, amount);
            }
        }
        _ => return Err(Failure::unsupported("weapon.effect", r.name)),
    }
    Ok(())
}
