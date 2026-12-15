use super::*;

pub(super) fn apply(r: &Rule<'_>, e: &mut Effects<'_>) -> Result<()> {
    let k = r.factor();
    match r.name {
        "AquilaFavonia"
        | "SkywardBlade"
        | "TheFlute"
        | "SacrificialSword"
        | "AmenomaKageuchi"
        | "FavoniusSword"
        | "FilletBlade"
        | "TravelersHandySword"
        | "SilverSword"
        | "DullBlade"
        | "SwordOfNarzissenkreuz" => (),
        "MistsplitterReforged" => {
            e.group(ELEMENTS, 0.12 * k);
            e.add(
                elements(r.element).0,
                r.table("emblem_level", &[0., 0.08, 0.16, 0.28])? * k,
            );
        }
        "FreedomSworn" => {
            e.add(ATKPercentage, 0.20 * k * r.rate()?);
            e.group(
                &[BonusNormalAttack, BonusChargedAttack, BonusPlungingAttack],
                0.16 * k * r.rate()?,
            );
        }
        "PrimordialJadeCutter" => e.convert(HP, &[ATKFromSecondaryConversion], 0.012 * k),
        "TheBlackSword" => e.group(NORMAL_CHARGED, 0.20 * k),
        "TheAlleyFlash" => e.add(BonusBase, 0.12 * k * r.rate()?),
        "SwordOfDescension" => {
            if r.owner.starts_with("Aether") || r.owner.starts_with("Lumine") {
                e.add(ATKFixed, 66.)
            }
        }
        "PrototypeRancour" => e.group(&[ATKPercentage, DEFPercentage], 0.04 * k * r.stack()?),
        "IronSting" => e.add(BonusBase, 0.06 * k * r.stack()?),
        "FesteringDesire" => {
            e.add(BonusElementalSkill, 0.16 * k);
            e.add(CriticalElementalSkill, 0.06 * k);
        }
        "CinnabarSpindle" => e.add(DEFRatioElementalSkill, 0.40 * k * r.rate()?),
        "HarbingerOfDawn" => e.add(CriticalRate, 0.14 * k * r.rate()?),
        "SkyriderSword" => e.add(ATKPercentage, 0.12 * k * r.rate()?),
        "DarkIronSword" => e.add(ATKPercentage, 0.20 * k * r.rate()?),
        "HaranGeppakuFutsu" => {
            e.group(ELEMENTS, 0.12 * k);
            e.add(BonusNormalAttack, 0.20 * k * r.stack()?);
        }
        "CursedBlade" => e.add(ATKPercentage, 0.15 * r.rate()?),
        "PrizedIsshinBlade" => {
            if r.tier != 0 {
                return Err(Failure::unsupported("weapon.refine", r.tier + 1));
            }
            e.add(BonusBase, -0.50);
        }
        "XiphosMoonlight" => e.convert(ElementalMastery, &[Recharge], 0.00036 * k * r.rate()?),
        "KeyOfKhajNisut" => {
            e.convert(HP, &[ElementalMastery], 0.0012 * k * r.stack()?);
            e.convert(HP, &[ElementalMasteryExtra], 0.002 * k * r.rate()?);
        }
        "ToukabouShigure" => e.add(BonusBase, 0.16 * k * r.rate()?),
        "LightOfFoliarIncision" => e.convert(
            ElementalMastery,
            &[ExtraDmgNormalAttack, ExtraDmgElementalSkill],
            1.20 * k * r.rate()?,
        ),
        "WolfFang" => {
            e.group(&[BonusElementalSkill, BonusElementalBurst], 0.16 * k);
            e.add(CriticalElementalSkill, 0.02 * k * r.number("e_stack")?);
            e.add(CriticalElementalBurst, 0.02 * k * r.number("q_stack")?);
        }
        "FinaleOfTheDeep" => {
            e.add(ATKPercentage, 0.12 * k * r.number("rate1")?);
            e.capped(
                HP,
                &[ATKFromSecondaryConversion],
                0.006 * k,
                0.,
                150. * k,
                r.number("rate2")?,
            );
        }
        "FleuveCendreFerryman" => {
            e.add(CriticalElementalSkill, 0.08 * k);
            e.add(Recharge, 0.16 * k * r.rate()?);
        }
        "SplendorOfTranquilWaters" => {
            e.add(BonusElementalSkill, 0.08 * k * r.number("stack1")?);
            e.add(HPPercentage, 0.14 * k * r.number("stack2")?);
        }
        "UrakuMisugiri" => {
            let amount = k * (1. + r.rate()?);
            e.add(BonusNormalAttack, 0.16 * amount);
            e.add(BonusElementalSkill, 0.24 * amount);
        }
        "Absolution" => e.add(BonusBase, 0.16 * k * r.stack()?),
        "AthameArtis" => {
            e.add(CriticalDamageElementalBurst, 0.16 * k);
            e.add(
                ATKPercentage,
                0.2 * k * r.rate()? * if r.flag("magus")? { 1.75 } else { 1. },
            );
        }
        "FluteOfEzpitzal" => e.add(DEFPercentage, 0.16 * k * r.rate()?),
        // This small white ATK contribution is the legacy combat result.
        "SturdyBone" => e.add(ATKBase, 0.16 * k * r.rate()?),
        "PeakPatrolSong" => {
            e.add(DEFPercentage, 0.08 * k * r.stack()?);
            e.group(ELEMENTS, 0.10 * k * r.stack()?);
            e.capped(DEF, ALL_TYPES, 0.00008 * k, 0., 0.256 * k, r.rate()?);
        }
        "CalamityOfEshu" => {
            e.group(NORMAL_CHARGED, 0.20 * k * r.rate()?);
            e.group(
                &[CriticalNormalAttack, CriticalChargedAttack],
                0.08 * k * r.rate()?,
            );
        }
        "Azurelight" => {
            if r.flag("after_skill")? {
                e.add(ATKPercentage, 0.24 * k);
                if r.flag("zero_energy")? {
                    e.add(ATKPercentage, 0.24 * k);
                    e.add(CriticalDamage, 0.4 * k);
                }
            }
        }
        "MoonweaverDawn" => {
            let energy = r.number("max_energy")?;
            let add = if energy <= 40. {
                0.28
            } else if energy <= 60. {
                0.16
            } else {
                0.
            };
            e.add(BonusElementalBurst, (0.2 + add) * k);
        }
        "SerenitysCall" => e.add(
            HPPercentage,
            r.rate()? * k * if r.flag("full_moon")? { 0.32 } else { 0.16 },
        ),
        "LightbearingMoonshard" => {
            if r.flag("extra_active")? {
                e.add(EnhanceMoonCrystallize, 0.64 * k * r.rate()?)
            }
        }
        "HereticsMoltenBlade" => e.add(
            ATKPercentage,
            0.36 * k * r.number("movement_rate")? * r.rate()?,
        ),
        "WhitelakeFrostfeather" => {
            e.add(ATKPercentage, 0.08 * k * r.stack()? * r.rate()?);
            if r.stack()? >= 3. {
                e.group(STELLAR_CD, (0.5 + 0.15 * r.step()) * r.rate()?);
            }
        }
        "ExaiphanesBlade" => {
            if ["Aether", "Lumine", "Manekina"]
                .iter()
                .any(|prefix| r.owner.starts_with(prefix))
            {
                if r.tier >= 1 {
                    e.add(CriticalDamage, 0.06 * r.number("resonated_elements")?)
                }
                if r.flag("active")? {
                    e.add(
                        ATKPercentage,
                        [0.16, 0.20, 0.24, 0.32, 0.40][r.tier] * r.rate()?,
                    )
                }
            }
        }
        "BeyondTheChrysalis" => {
            if r.flag("on_field")? {
                e.add(
                    CriticalDamage,
                    (0.56 + 0.16 * r.step()) * r.number("loyal_rate")? / 100.,
                );
                e.add(StellarSwirlBonus, 0.36 * k * r.number("rebel_rate")? / 100.);
            }
        }
        "NewBough" => {
            let gain = r.number("stacks")? * r.rate()? * k;
            if r.flag("radiance")? {
                e.add(ATKPercentage, 0.06 * gain);
                e.group(STELLAR, 0.08 * gain);
            } else {
                e.add(ATKPercentage, 0.04 * gain);
                e.add(ElementalMastery, 20. * gain);
            }
        }
        "SilverLight" => e.add(ElementalMastery, 52. * k * r.number("stacks")?),
        _ => return Err(Failure::unsupported("weapon.effect", r.name)),
    }
    Ok(())
}
