use super::*;

pub(super) fn apply(r: &Rule<'_>, e: &mut Effects<'_>) -> Result<()> {
    let k = r.factor();
    match r.name {
        "SkywardSpine"
        | "FavoniusLance"
        | "DragonspineSpear"
        | "CrescentPike"
        | "Halberd"
        | "IronPoint"
        | "BeginnersProtector"
        | "RightfulReward"
        | "DialoguesOfTheDesertSages" => (),
        "EngulfingLightning" => {
            e.add(Recharge, (0.30 + 0.05 * r.step()) * r.rate()?);
            e.capped(
                Recharge,
                &[ATKPercentage],
                0.28 * k,
                1.,
                0.80 + 0.10 * r.step(),
                1.,
            );
        }
        "PrimordialJadeWingedSpear" => {
            e.add(ATKPercentage, (0.032 + 0.007 * r.step()) * r.stack()?);
            e.add(BonusBase, 0.12 * k * r.number("full_rate")?);
        }
        "CalamityQueller" => {
            e.group(ELEMENTS, 0.12 * k);
            e.add(
                ATKPercentage,
                0.032 * k * r.stack()? * (1. + r.number("backend_rate")?),
            );
        }
        "StaffOfHoma" => e.convert(
            HP,
            &[ATKFromSecondaryConversion],
            0.008 * k + (0.01 + 0.002 * r.step()) * r.number("be50_rate")?,
        ),
        "PrototypeStarglitter" => e.group(NORMAL_CHARGED, 0.08 * k * r.stack()?),
        "KitainCrossSpear" => e.add(BonusElementalSkill, 0.06 * k),
        "TheCatch" => {
            e.add(BonusElementalBurst, 0.16 * k);
            e.add(CriticalElementalBurst, 0.06 * k);
        }
        "Deathmatch" => {
            if r.flag("ge2")? {
                e.group(&[ATKPercentage, DEFPercentage], 0.16 * k)
            } else {
                e.add(ATKPercentage, 0.24 * k)
            }
        }
        "BlackTassel" => e.add(BonusBase, 0.4 * k * r.rate()?),
        "WhiteTassel" => e.add(BonusNormalAttack, 0.24 * k),
        "Moonpiercer" => e.add(ATKPercentage, 0.16 * k * r.rate()?),
        "MissiveWindspear" => {
            e.add(ATKPercentage, 0.12 * k * r.rate()?);
            e.add(ElementalMastery, 48. * k * r.rate()?);
        }
        "StaffOfTheScarletSands" => e.convert(
            ElementalMastery,
            &[ATKFromSecondaryConversion],
            k * (0.52 + 0.28 * r.stack()?),
        ),
        "BalladOfTheFjords" => {
            if r.flag("use_effect")? {
                e.add(ElementalMastery, 120. * k)
            }
        }
        "CrimsonMoonsSemblance" => e.add(
            BonusBase,
            (0.12 + 0.04 * r.step()) * (r.number("rate1")? + 2. * r.number("rate2")?),
        ),
        "LumidouceElegy" => e.add(BonusBase, (0.18 + 0.05 * r.step()) * r.stack()?),
        "FootprintOfTheRainbow" => e.add(DEFPercentage, 0.16 * k * r.rate()?),
        "MountainBracingBolt" => e.add(BonusElementalSkill, 0.12 * k * (1. + r.rate()?)),
        "TamayurateiNoOhanashi" => e.add(ATKPercentage, 0.20 * k * r.rate()?),
        "FracturedHalo" => {
            if r.flag("after_skill_burst")? {
                e.add(ATKPercentage, 0.24 * k);
                if r.flag("has_shield")? {
                    e.add(EnhanceMoonelectro, 0.40 * k)
                }
            }
        }
        "SymphonistOfScents" => e.add(
            ATKPercentage,
            k * (0.12 * r.number("off_field_rate")? + 0.32 * r.number("sweet_echoes_rate")?),
        ),
        "BloodsoakedRuins" => {
            e.add(
                EnhanceMoonelectro,
                (0.36 + 0.12 * r.step()) * r.number("after_burst_rate")?,
            );
            if r.flag("elegy_active")? {
                e.add(CriticalDamage, 0.28 * k)
            }
        }
        "SacrificersStaff" => {
            e.add(ATKPercentage, 0.08 * k * r.stack()?);
            e.add(Recharge, 0.06 * k * r.stack()?);
        }
        "ProspectorsShovel" => {
            e.add(EnhanceElectroCharged, 0.48 * k);
            e.add(
                EnhanceMoonelectro,
                k * if r.number("moon_state")? == 2. {
                    0.24
                } else {
                    0.12
                },
            );
        }
        "DisasterAndRemorse" => {
            let gain = 0.4 * k * if r.flag("is_secret_arts")? { 1.75 } else { 1. };
            e.group(NORMAL_CHARGED, gain * r.number("rate_wushe")?);
            e.group(
                &[BonusElementalSkill, BonusElementalBurst],
                gain * r.number("rate_wuyu")?,
            );
        }
        "Frostbreath" => {
            if r.flag("active")? {
                e.add(ATKPercentage, 0.2 * k * r.rate()?)
            }
        }
        "SongOfTheVigil" => {
            if r.flag("stellar_active")? {
                e.add(ATKPercentage, 0.2 * k * r.rate()?)
            }
        }
        _ => return Err(Failure::unsupported("weapon.effect", r.name)),
    }
    Ok(())
}
