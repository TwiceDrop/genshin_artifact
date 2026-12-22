use super::*;

pub(super) fn apply(r: &Rule<'_>, e: &mut Effects<'_>) -> Result<()> {
    let k = r.factor();
    match r.name {
        "SkywardPride"
        | "SnowTombedStarsilver"
        | "FavoniusGreatsword"
        | "SacrificialGreatsword"
        | "PrototypeArchaic"
        | "DebateClub"
        | "WhiteIronGreatsword"
        | "OldMercsPal"
        | "WasterGreatsword" => (),
        "WolfsGravestone" => e.add(ATKPercentage, 0.4 * k * r.rate()?),
        "SongOfBrokenPines" => e.add(ATKPercentage, 0.2 * k * r.rate()?),
        "RedhornStonethresher" => e.group(&[DEFRatioNormalAttack, DEFRatioChargedAttack], 0.4 * k),
        "Whiteblind" => e.group(&[ATKPercentage, DEFPercentage], 0.06 * k * r.stack()?),
        "TheBell" => e.add(BonusBase, 0.12 * k * r.rate()?),
        "KatsuragikiriNagamasa" => e.add(BonusElementalSkill, 0.06 * k),
        "SerpentSpine" => e.add(BonusBase, (0.06 + 0.01 * r.step()) * r.stack()?),
        "LuxuriousSeaLord" => e.add(BonusElementalBurst, 0.12 * k),
        "SkyriderGreatsword" => e.add(ATKPercentage, (0.06 + 0.01 * r.step()) * r.stack()?),
        "FerrousShadow" => e.add(BonusChargedAttack, (0.30 + 0.05 * r.step()) * r.rate()?),
        "Quartz" => e.add(ATKPercentage, 0.2 * k * r.rate()?),
        "BeaconOfTheReedSea" => {
            e.add(ATKPercentage, 0.4 * k * r.number("rate_atk")?);
            e.add(HPPercentage, 0.32 * k * r.number("rate_hp")?);
        }
        "MailedFlower" => {
            e.add(ATKPercentage, 0.12 * k * r.rate()?);
            e.add(ElementalMastery, 48. * k * r.rate()?);
        }
        "TalkingStick" => {
            e.add(ATKPercentage, 0.16 * k * r.number("rate1")?);
            e.group(ELEMENTS, 0.12 * k * r.number("rate2")?);
        }
        "TidalShadow" => e.add(ATKPercentage, 0.24 * k * r.rate()?),
        "UltimateOverlordsMegaMagicSword" => e.add(ATKPercentage, 0.12 * k * r.rate()?),
        "Verdict" => e.add(BonusElementalSkill, 0.18 * k * r.stack()?),
        "EarthShaker" => e.add(BonusElementalSkill, 0.16 * k * r.rate()?),
        "FangOfTheMountainKing" => e.group(
            &[BonusElementalSkill, BonusElementalBurst],
            0.10 * k * r.stack()?,
        ),
        "FruitfulHook" => {
            e.add(CriticalPlungingAttack, 0.16 * k);
            e.group(
                &[BonusNormalAttack, BonusChargedAttack, BonusPlungingAttack],
                0.16 * k * r.rate()?,
            );
        }
        "AThousandBlazingSuns" => {
            let gain = k * r.number("rate1")? * (1. + 0.75 * r.number("rate2")?);
            e.add(CriticalDamage, 0.20 * gain);
            e.add(ATKPercentage, 0.28 * gain);
        }
        "MasterKey" => {
            if r.flag("enable")? {
                e.add(
                    ElementalMastery,
                    k * if r.number("moon_state")? == 2. {
                        120.
                    } else {
                        60.
                    },
                );
            }
        }
        "GestOfTheMightyWolf" => {
            let gain = (0.075 + 0.02 * r.step()) * r.stack()?;
            e.add(BonusBase, gain);
            if r.flag("ritual_active")? {
                e.add(CriticalDamage, gain)
            }
        }
        "FlameForgedInsight" => e.add(ElementalMastery, 60. * k * r.number("uptime")?),
        "ATeaspoonOfTranscendence" => {
            if r.flag("atk_active")? {
                e.add(ATKPercentage, 0.28 * k)
            }
            e.add(
                EnhanceStellarSuperconduct,
                0.16 * k * r.number("transcend_stacks")?,
            );
        }
        "ForgedByTheGoldenMelody" => {
            let mut apply = |state, rate| {
                if state == 0. {
                    e.add(ATKPercentage, 0.18 * k * rate)
                } else if state == 1. {
                    e.add(ElementalMastery, 120. * k * rate)
                } else {
                    e.group(STELLAR, 0.28 * k * rate)
                }
            };
            let state = r.table("state", &[0., 1., 2.])?;
            apply(state, r.rate()?);
            if r.flag("counterpoint_active")? {
                let second = r.table("counterpoint_state", &[state, 0., 1., 2.])?;
                apply(second, r.number("counterpoint_rate")?);
            }
        }
        "TorrentsOfSpring" => {
            if r.flag("standard_active")? {
                let upgraded = r.flag("stellar_hit")?;
                if upgraded {
                    e.add(ATKPercentage, 0.16 * k)
                }
                e.add(
                    EnhanceStellarSuperconduct,
                    crate::equipment::torrents_bonus(k, upgraded),
                );
            }
        }
        _ => return Err(Failure::unsupported("weapon.effect", r.name)),
    }
    Ok(())
}
