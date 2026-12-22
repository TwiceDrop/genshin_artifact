use crate::{
    input::{Buff, Input},
    panel::{elements, Panel, Stat::*},
    timeline::Element,
    Failure, Result,
};
use serde_json::Value;
use std::collections::HashSet;

pub fn lunar_strength(name: &str, p: &Value) -> f64 {
    let r = p["refine"].as_f64().expect("refine in lunar weapon schema");
    let rate = |k: &str| p[k].as_f64().expect("coverage in lunar weapon schema");
    match name {
        "NightweaversLookingGlass"
            if p["northernmost_runo_active"] == true && p["crescent_verse_active"] == true =>
        {
            (0.3 + 0.1 * r) * rate("overlap_rate")
        }
        "GoldenFrostboundOath"
            if p["recipient_is_wielder"] != true
                && p["favor_active"] == true
                && p["moondrift_present"] == true =>
        {
            (0.15 + 0.05 * r) * rate("rate")
        }
        "FracturedHalo" if p["edict_active"] == true => (0.3 + 0.1 * r) * rate("rate"),
        _ => 0.,
    }
}

pub(super) fn shared_set(name: &str) -> Option<&'static str> {
    match name {
        "Instructor4" => Some("Instructor"),
        "NoblesseOblige4" => Some("NoblesseOblige"),
        "ArchaicPetra4" => Some("ArchaicPetra"),
        "ViridescentVenerer4" => Some("ViridescentVenerer"),
        "TenacityOfTheMillelith4" => Some("TenacityOfTheMillelith"),
        "DeepwoodMemories4" => Some("DeepwoodMemories"),
        "HeavensGift4" => Some("HeavensGift"),
        "ScrollOfTheHeroOfCinderCity4" => Some("ScrollOfTheHeroOfCinderCity"),
        "HeartOfTheFurnace4" => Some("HeartOfTheFurnace"),
        "SongOfDaysPast4" => Some("SongOfDaysPast"),
        _ => None,
    }
}

pub fn apply(
    input: &Input,
    b: &Buff,
    p: &Value,
    panel: &mut Panel,
    shared: &mut super::SharedSets,
) -> Result<()> {
    let name = b.name.as_str();
    let source = b.source.as_deref().unwrap_or(name);
    let who = input.character.name.as_str();
    let set = shared_set(name);
    let mut add = |key, amount| {
        let amount = match set {
            Some(set) => shared.claim(set, key, amount),
            None => amount,
        };
        panel.add(source, key, amount);
    };
    let n = |k: &str| p[k].as_f64().expect("numeric support field");
    let flag = |k: &str| p[k] == true;
    let r = || n("refine");
    let rate = || n("rate");
    let element = |v: &Value| {
        serde_json::from_value::<Element>(v.clone()).map_err(|_| Failure::unsupported("element", v))
    };
    let status = [
        p["recipient_on_field"].as_bool(),
        input
            .team_effects
            .as_ref()
            .and_then(|t| t.recipient_on_field),
        input.team_effects.as_ref().and_then(|t| t.on_field),
        input.character.params[who]["on_field"].as_bool(),
    ];
    let front = status.iter().flatten().next().copied() != Some(false);
    let allowed = !status.contains(&Some(false));
    match name {
        "FreedomSworn" | "SongOfBrokenPines" | "ElegyOfTheEnd" => {
            add(ATKPercentage, 0.15 + 0.05 * r());
            match name {
                "FreedomSworn" => {
                    for slot in [BonusNormalAttack, BonusChargedAttack, BonusPlungingAttack] {
                        add(slot, 0.12 + 0.04 * r());
                    }
                }
                "SongOfBrokenPines" => add(SpeedNormalAttack, 0.09 + 0.03 * r()),
                _ => add(ElementalMastery, 75. + 25. * r()),
            }
        }
        "AthameArtis" => {
            if front && !flag("recipient_is_wielder") {
                add(
                    ATKPercentage,
                    (0.12 + 0.04 * r()) * if flag("magus") { 1.75 } else { 1. },
                );
            }
        }
        "WolfsGravestone" => add(ATKPercentage, 0.3 + 0.1 * r()),
        "ThrillingTalesOfDragonSlayers" => add(ATKPercentage, (0.18 + 0.06 * r()) * n("ratio")),
        "AThousandFloatingDreams" => add(ElementalMastery, 38. + 2. * r()),
        "HakushinRing" => add(
            elements(element(&p["element"])?).0,
            (0.075 + 0.025 * r()) * n("ratio"),
        ),
        "SapwoodBlade" => add(ElementalMastery, (45. + 15. * r()) * rate()),
        "Moonpiercer" => add(ATKPercentage, (0.12 + 0.04 * r()) * n("ratio")),
        "XiphosMoonlight" => add(Recharge, (0.00027 + 0.00009 * r()) * n("em") * 0.3),
        "MakhairaAquamarine" | "WanderingEvenstar" => add(
            ATKFromSecondaryConversion,
            (0.18 + 0.06 * r()) * n("em") * 0.3,
        ),
        "KeyOfKhajNisut" => add(ElementalMastery, (0.0015 + 0.0005 * r()) * n("hp")),
        "PeakPatrolSong" => {
            let amount = (n("def") * 0.001 * (0.06 + 0.02 * r())).min(0.192 + 0.064 * r()) * rate();
            for slot in [
                PyroBonus,
                HydroBonus,
                CryoBonus,
                ElectroBonus,
                AnemoBonus,
                GeoBonus,
                DendroBonus,
            ] {
                add(slot, amount);
            }
        }
        "NightweaversLookingGlass" => {
            let bonus = lunar_strength(name, p);
            add(EnhanceBloom, 3. * bonus);
            add(EnhanceHyperbloom, 2. * bonus);
            add(EnhanceBurgeon, 2. * bonus);
            add(EnhanceMoonbloom, bonus);
        }
        "GoldenFrostboundOath" => {
            let v = lunar_strength(name, p);
            add(GeoBonus, v);
            add(EnhanceMoonCrystallize, v);
        }
        "FracturedHalo" => add(EnhanceMoonelectro, lunar_strength(name, p)),
        "StarcallersWatch" => {
            if front {
                add(BonusBase, (0.21 + 0.07 * r()) * rate());
            }
        }
        "CranesEchoingCall" => add(BonusPlungingAttack, (0.15 + 0.13 * r()) * rate()),
        "AngelosHeptades" => {
            let off = flag("secret_arts_offfield");
            if (off && p["recipient_is_magus"] != false) || (!off && front) {
                let value = (n("atk") * 0.001 * (0.07 + 0.03 * r())).min(0.18 + 0.08 * r());
                add(BonusBase, if off { value * 0.5 } else { value });
            }
        }
        "TorrentsOfSpringSupport" => {
            if allowed {
                add(
                    EnhanceStellarSuperconduct,
                    crate::equipment::torrents_bonus(0.75 + 0.25 * r(), flag("stellar_hit")),
                );
            }
        }
        "SymphonistOfScents" => add(ATKPercentage, (0.24 + 0.08 * r()) * rate()),
        "Instructor4" => add(ElementalMastery, 120.),
        "NoblesseOblige4" => add(ATKPercentage, 0.2),
        "ArchaicPetra4" => add(elements(element(&p["element"])?).0, 0.35),
        "ViridescentVenerer4" => add(elements(element(&p["element"])?).1, 0.4),
        "TenacityOfTheMillelith4" => {
            add(ATKPercentage, 0.2);
            add(ShieldStrength, 0.3);
        }
        "DeepwoodMemories4" => add(ResMinusDendro, 0.3 * rate()),
        "HeavensGift4" | "ScrollOfTheHeroOfCinderCity4" => {
            let upgraded = flag("is_secret_arts");
            let (keys, bonus): (&[&str], _) = if name == "HeavensGift4" {
                if upgraded {
                    (&["elements1", "elements2"], 0.4 * rate())
                } else {
                    (&["elements1"], 0.2 * rate())
                }
            } else {
                (&["elements"], 0.12 * n("rate1") + 0.28 * n("rate2"))
            };
            let mut seen = HashSet::new();
            for &key in keys {
                for item in p[key].as_array().expect("element list") {
                    let e = element(item)?;
                    if seen.insert(e) {
                        add(elements(e).0, bonus);
                    }
                }
            }
        }
        "SongOfDaysPast4" => add(ExtraDmgBase, 0.08 * n("regeneration").min(15000.) * rate()),
        "SpinMoonSerenade" | "RealmMirrorNight" => {
            let claim = rate();
            if ![0., 0.1, 0.2].iter().any(|v| (claim - v).abs() < 1e-9) {
                return Err(Failure::unsupported("rate", claim));
            }
            let choice = super::moon_override(input);
            if !flag("effect_active") || choice == Some(0.) {
                return Ok(());
            }
            let raw = &b.config[name];
            let mastery = if name == "SpinMoonSerenade" && raw["mode"].as_f64() != Some(0.) {
                let mode = choice.or_else(|| {
                    input.artifact_config.as_ref()?["config_spin_moon_serenade"]["moon_state"]
                        .as_f64()
                });
                60. * mode.unwrap_or_else(|| n("mode"))
            } else {
                0.
            };
            panel.moon_claim(name, claim, mastery);
        }
        "HeartOfTheFurnace4"
        | "BreezeborneRefrainSupport"
        | "SandroneC1"
        | "QiqiTalent2StellarConduct" => {
            let amount = match name {
                "HeartOfTheFurnace4" => 0.5 * rate(),
                "BreezeborneRefrainSupport" => (0.18 + 0.06 * r()) * rate(),
                "SandroneC1" => 0.3,
                _ => 0.5,
            };
            add(StellarSwirlBonus, amount);
            add(EnhanceStellarSuperconduct, amount);
        }
        "SandroneTalent1" | "VesnaTalent1" => {
            let value = (0.00007 * n("atk")).min(0.14);
            if name == "SandroneTalent1" {
                add(StellarConductBaseBonus, value);
                add(StellarSwirlBaseBonus, value);
            } else if who != "Vesna" {
                add(StellarSwirlBaseBonus, value * n("coverage"));
            }
        }
        "QiqiC6StellarConduct" => {
            if who != "Qiqi" && allowed {
                add(StellarConductFlat, 6. * n("atk"));
                add(StellarSwirlFlat, 6. * n("atk"));
            }
        }
        "VodyanitsaA1" => add(ResMinusAnemo, 0.35),
        "VodyanitsaE" => {
            let level = n("e_level");
            let shred = if level <= 10. {
                0.15 + level * 0.015
            } else {
                0.30 + (level - 10.) * 0.018
            };
            add(ResMinusHydro, shred);
            add(ResMinusCryo, shred);
        }
        "VodyanitsaA4" => {
            let hp = (n("hp") - 40000.).clamp(0., 25000.);
            if flag("ordinary_mode") {
                if flag("on_field") {
                    add(ExtraDmgHydro, hp * 0.14);
                    add(ExtraDmgCryo, hp * 0.14);
                }
            } else {
                add(StellarSwirlFlat, 0.26 * hp);
                add(StellarConductFlatCryo, 0.26 * hp);
            }
        }
        "VodyanitsaC1" => {
            if n("constellation") >= 1. {
                add(ATKFixed, 0.008 * n("hp"));
            }
        }
        "VodyanitsaC2" => {
            if n("constellation") >= 2. && (flag("on_field") || n("constellation") >= 6.) {
                if flag("ordinary_mode") {
                    add(CriticalDamageHydro, 0.5);
                    add(CriticalDamageCryo, 0.5);
                    // Direct stellar hits inherit elemental crit from the panel.
                    // Cancel only C2's ordinary bonus, and only for its elements.
                    add(StellarSwirlCritDamageHydroCryo, -0.5);
                    add(StellarConductCritDamageCryo, -0.5);
                } else {
                    add(StellarSwirlCritDamage, 0.6);
                    add(StellarConductCritDamageCryo, 0.6);
                }
            }
        }
        "VodyanitsaC6" => {
            if n("constellation") >= 6. {
                add(HydroBonus, 0.6);
                add(CryoBonus, 0.6);
                add(StellarSwirlElevation, 0.25);
            }
        }
        "VodyanitsaSignature" => {
            if flag("on_field") && front {
                let hp = (n("hp") - 40000.).clamp(0., 20000.);
                add(
                    ATKPercentage,
                    hp / 10000.
                        * (0.03 + 0.01 * r())
                        * n("stacks")
                        * if flag("boosted") { 1.75 } else { 1. },
                );
            }
        }
        "ValeriyC2" => {
            if who != "Valeriy" {
                add(ElementalMastery, 100.);
            }
        }
        "ValeriyC6" => {
            if who != "Valeriy" {
                add(CriticalElectro, 0.1);
                add(StellarConductCritDamageElectro, 0.4);
            }
        }
        "ValeriyDirective" => {
            if who != "Valeriy" && allowed {
                const RATIO: [f64; 15] = [
                    0.2432, 0.26144, 0.27968, 0.304, 0.32224, 0.34048, 0.3648, 0.38912, 0.41344,
                    0.43776, 0.46208, 0.4864, 0.5168, 0.5472, 0.5776,
                ];
                let v = n("atk")
                    * (RATIO[n("talent_level") as usize - 1]
                        + if flag("ascended") {
                            0.003 * n("momentum")
                        } else {
                            0.
                        });
                if flag("radiance") {
                    add(StellarConductFlatElectro, 3. * v);
                } else {
                    add(ExtraDmgElectro, v);
                }
            }
        }
        "MityaSupport" | "MityaA1" | "MityaStellarBlessing" | "MityaC1" | "MityaC2" | "MityaC6" => {
            if who != "Mitya" {
                let wants = |key: &str| {
                    name == key
                        || name == "MityaSupport"
                            && !input
                                .buffs
                                .iter()
                                .any(|x| x.name == key && super::selected(x, who))
                };
                if wants("MityaStellarBlessing") {
                    add(StellarConductBaseBonus, (n("em") * 0.00028).min(0.14));
                }
                if wants("MityaA1") && n("ascension") >= 1. && n("core_mode") == 1. {
                    add(
                        ElementalMastery,
                        30. * n("beacons").min(if n("constellation") >= 1. { 5. } else { 4. }),
                    );
                }
                if wants("MityaC1") && allowed && n("constellation") >= 1. && n("core_mode") > 0. {
                    add(CriticalDamage, 0.4);
                }
                if wants("MityaC2") && n("constellation") >= 2. && n("core_mode") > 0. {
                    if n("core_mode") == 1. {
                        add(ElementalMastery, 123.);
                    } else if allowed {
                        add(ElementalMastery, 234.);
                    }
                    if flag("polestar") {
                        add(ResMinusElectro, 0.2);
                        add(ResMinusCryo, 0.2);
                    }
                }
                if wants("MityaC6") && n("constellation") >= 6. {
                    add(StellarConductElevation, 0.2);
                }
            }
        }
        _ => return Err(Failure::unsupported("name", name)),
    }
    Ok(())
}
