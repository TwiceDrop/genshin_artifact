use super::*;

// Only the common uptime of both states can activate their joint effect.
fn overlap(r: &Rule<'_>, a: f64, b: f64) -> Result<f64> {
    if a == 0. || b == 0. {
        return Ok(0.);
    }
    let lo = (a + b - 1.).max(0.);
    let hi = a.min(b);
    let value = r.number("overlap_rate")?;
    if (lo..=hi).contains(&value) {
        return Ok(value);
    }
    if value == -1. && (hi - lo).abs() < 1e-12 {
        return Ok(hi);
    }
    Err(Failure::unsupported(
        format!("weapon.params.{}.overlap_rate", r.name),
        value,
    ))
}

pub(super) fn apply(r: &Rule<'_>, e: &mut Effects<'_>) -> Result<()> {
    let k = r.factor();
    match r.name {
        "SacrificialFragments"
        | "PrototypeAmber"
        | "HakushinRing"
        | "Frostbearer"
        | "FavoniusCodex"
        | "EyeOfPerception"
        | "OtherworldlyStory"
        | "ThrillingTalesOfDragonSlayers"
        | "PocketGrimoire"
        | "ApprenticesNotes"
        | "AshGravenDrinkingHorn" => (),
        "LostPrayerToTheSacredWinds" | "MappaMare" => e.group(ELEMENTS, 0.08 * k * r.stack()?),
        "SkywardAtlas" => e.group(ELEMENTS, 0.12 * k),
        "EverlastingMoonglow" => e.add(HPRatioNormalAttack, 0.01 + 0.005 * r.step()),
        "WindAndSong" | "EmeraldOrb" => e.add(ATKPercentage, 0.2 * k * r.rate()?),
        "TheWidsith" => {
            e.add(ATKPercentage, 0.6 * k * r.number("t1_rate")?);
            e.group(ELEMENTS, 0.48 * k * r.number("t2_rate")?);
            e.add(ElementalMastery, 240. * k * r.number("t3_rate")?);
        }
        "SolarPearl" => {
            e.group(
                &[BonusElementalSkill, BonusElementalBurst],
                0.2 * k * r.number("rate1")?,
            );
            e.add(BonusNormalAttack, 0.2 * k * r.number("rate2")?);
        }
        "DodocoTales" => {
            e.add(BonusChargedAttack, 0.16 * k * r.number("rate1")?);
            e.add(ATKPercentage, 0.08 * k * r.number("rate2")?);
        }
        "KagurasVerity" => {
            e.add(BonusElementalSkill, 0.12 * k * r.stack()?);
            e.group(ELEMENTS, 0.12 * k * r.number("full_rate")?);
        }
        "OathswornEye" => e.add(Recharge, 0.24 * k * r.rate()?),
        "TwinNephrite" => e.add(ATKPercentage, (0.12 + 0.02 * r.step()) * r.rate()?),
        "AmberBead" => e.group(ELEMENTS, 0.06 * k * r.stack()?),
        "FruitOfFulfillment" => {
            e.add(ElementalMastery, (24. + 3. * r.step()) * r.stack()?);
            e.add(ATKPercentage, -0.05 * r.stack()?);
        }
        "AThousandFloatingDreams" => {
            e.add(ElementalMastery, 32. * k * r.number("same_count")?.min(3.));
            e.group(
                ELEMENTS,
                (0.10 + 0.04 * r.step()) * r.number("diff_count")?.min(3.),
            );
        }
        "TulaytullahsRemembrance" => e.add(BonusNormalAttack, 0.048 * k * r.stack()?),
        "JadeFallsSplendor" => e.dependent.push(Scale::PerThousandHp {
            target: Some(elements(r.element).0),
            amount: 0.003 + 0.002 * r.step(),
            limit: 0.12 + 0.08 * r.step(),
            rate: r.rate()?,
        }),
        "SacrificialJade" => {
            e.add(HPPercentage, 0.32 * k * r.rate()?);
            e.add(ElementalMastery, 40. * k * r.rate()?);
        }
        "FlowingPurity" => {
            e.group(ELEMENTS, 0.08 * k * r.number("rate1")?);
            e.dependent.push(Scale::PerThousandHp {
                target: None,
                amount: 0.02 * k,
                limit: 0.12 * k,
                rate: r.number("rate2")?,
            });
        }
        "BalladOfTheBoundlessBlue" => {
            e.add(BonusNormalAttack, 0.08 * k * r.stack()?);
            e.add(BonusChargedAttack, 0.06 * k * r.stack()?);
        }
        "CashflowSupervision" => {
            // The release family differs from the extension values.
            let normal = if crate::catalog::uses_extension(r.owner) {
                0.16 * k
            } else {
                0.052 + 0.04 * r.step()
            };
            e.add(BonusNormalAttack, normal * r.stack()?);
            e.group(
                &[BonusChargedAttack, EnhanceStellarSuperconduct],
                0.14 * k * r.stack()?,
            );
        }
        "TomeOfTheEternalFlow" => e.add(BonusChargedAttack, (0.14 + 0.04 * r.step()) * r.stack()?),
        "CranesEchoingCall" => e.add(BonusPlungingAttack, (0.28 + 0.13 * r.step()) * r.rate()?),
        "RingOfYaxche" => e.dependent.push(Scale::PerThousandHp {
            target: Some(BonusNormalAttack),
            amount: 0.006 + 0.001 * r.step(),
            limit: 0.16 * k,
            rate: 1.,
        }),
        "SurfsUp" => e.add(BonusNormalAttack, 0.12 * k * r.stack()?),
        "WaveridingWhirl" => e.add(
            HPPercentage,
            k * r.rate()? * (0.2 + 0.12 * r.number("hydro_count")?.min(2.)),
        ),
        "StarcallersWatch" => {
            if r.flag("use_buff")? {
                e.add(BonusBase, 0.28 * k * r.rate()?)
            }
        }
        "SunnyMorningSleepIn" => e.add(
            ElementalMastery,
            k * (120. * r.number("rate1")? + 96. * r.number("rate2")? + 32. * r.number("rate3")?),
        ),
        "VividNotions" => e.add(
            CriticalDamagePlungingAttack,
            k * (0.28 * r.number("rate1")? + 0.40 * r.number("rate2")?),
        ),
        "NightweaversLookingGlass" | "ReliquaryOfTruth" => {
            let night = r.name == "NightweaversLookingGlass";
            let (first, second) = if night {
                ("northernmost_runo_active", "crescent_verse_active")
            } else {
                ("false_secret_active", "true_moon_active")
            };
            let skill = if r.flag(first)? {
                r.number("skill_rate")?
            } else {
                0.
            };
            let moon = if r.flag(second)? {
                r.number("lunar_rate")?
            } else {
                0.
            };
            let both = overlap(r, skill, moon)?;
            if night {
                e.add(ElementalMastery, 60. * k * (skill + moon));
                e.add(EnhanceBloom, 1.2 * k * both);
                e.group(&[EnhanceHyperbloom, EnhanceBurgeon], 0.8 * k * both);
                e.add(EnhanceMoonbloom, 0.4 * k * both);
            } else {
                e.add(ElementalMastery, 80. * k * (skill + 0.5 * both));
                e.add(CriticalDamage, 0.24 * k * (moon + 0.5 * both));
            }
        }
        "DawningFrost" => e.add(
            ElementalMastery,
            k * (72. * r.number("rate_charged")? + 48. * r.number("rate_skill")?),
        ),
        "EtherlightSpindlelute" => e.add(ElementalMastery, 100. * k * r.rate()?),
        "BlackmarrowLantern" => {
            e.add(EnhanceBloom, 0.48 * k);
            e.add(
                EnhanceMoonbloom,
                k * if r.number("moon_state")? == 2. {
                    0.24
                } else {
                    0.12
                },
            );
        }
        "NocturnesCurtainCall" => {
            let rate = r.number("sacred_wine_uptime")?;
            e.add(HPPercentage, (0.14 + 0.02 * r.step()) * rate);
            e.add(CriticalDamageMoonReaction, (0.6 + 0.2 * r.step()) * rate);
        }
        "AngelosHeptades" => e.capped(
            ATK,
            &[BonusBase],
            (0.10 + 0.03 * r.step()) / 1000.,
            0.,
            0.26 + 0.08 * r.step(),
            r.number("shield_rate")?,
        ),
        "ClashOfKings" => {
            if r.flag("active")? {
                e.add(ATKPercentage, 0.2 * k * r.rate()?);
                e.add(ElementalMastery, 100. * k * r.rate()?);
            }
        }
        "HymnOfTheMaelstrom" => {
            let layers = r.number("stacks")? * if r.flag("boosted")? { 1.75 } else { 1. };
            e.add(HPPercentage, 0.04 * k * layers);
            if r.flag("on_field")? {
                let hp = r.number("hp")?;
                if hp > 0. {
                    e.add(
                        ATKPercentage,
                        ((hp - 40000.).max(0.) * 0.000004).min(0.08) * k * layers,
                    )
                } else {
                    e.capped(HP, &[ATKPercentage], 0.000004 * k, 40000., 0.08 * k, layers)
                }
            }
        }
        "WintersHeavyHeart" => {
            let cryo = r.number("cryo_count")?;
            let electro = r.number("electro_count")?;
            let gain = r.rate()? * k;
            if r.flag("radiance")? {
                e.add(ElementalMastery, 20. * gain * (cryo + electro));
                e.group(STELLAR, 0.06 * gain * (cryo + electro));
            } else {
                e.add(ElementalMastery, 24. * gain * cryo);
                e.add(ATKPercentage, 0.048 * gain * electro);
            }
        }
        "StarsealedEdict" => {
            if r.flag("skill_active")? {
                let stacks = r.number("stacks")?;
                e.add(ElementalMastery, k * (48. + 24. * stacks));
                if r.flag("radiance")? {
                    e.add(StellarConductCritDamage, 0.12 * k * stacks)
                }
            }
        }
        _ => return Err(Failure::unsupported("weapon.effect", r.name)),
    }
    Ok(())
}
