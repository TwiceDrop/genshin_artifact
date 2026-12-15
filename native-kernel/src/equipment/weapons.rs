//! Weapon passives contribute once per build. Only the terms depending on
//! rolled stats are evaluated again for each optimizer candidate.
mod bow;
mod catalyst;
mod claymore;
mod polearm;
mod sword;

use super::fields;
use crate::{
    input::{Config, Weapon},
    panel::{
        elements, Panel,
        Stat::{self, *},
    },
    timeline::Element,
    Failure, Result,
};

const ELEMENTS: &[Stat] = &[
    PyroBonus,
    CryoBonus,
    HydroBonus,
    ElectroBonus,
    GeoBonus,
    AnemoBonus,
    DendroBonus,
];
const ALL_TYPES: &[Stat] = &[
    PyroBonus,
    CryoBonus,
    HydroBonus,
    ElectroBonus,
    GeoBonus,
    AnemoBonus,
    DendroBonus,
    PhysicalBonus,
];
const NORMAL_CHARGED: &[Stat] = &[BonusNormalAttack, BonusChargedAttack];
const STELLAR: &[Stat] = &[StellarSwirlBonus, EnhanceStellarSuperconduct];
const STELLAR_CD: &[Stat] = &[StellarSwirlCritDamage, StellarConductCritDamage];

struct Rule<'a> {
    name: &'a str,
    owner: &'a str,
    element: Element,
    tier: usize,
    config: Option<Config<'a>>,
}

impl Rule<'_> {
    fn number(&self, key: &str) -> Result<f64> {
        self.config.as_ref().expect("configured weapon").number(key)
    }
    fn flag(&self, key: &str) -> Result<bool> {
        self.config.as_ref().expect("configured weapon").flag(key)
    }
    fn rate(&self) -> Result<f64> {
        self.number("rate")
    }
    fn stack(&self) -> Result<f64> {
        self.number("stack")
    }
    fn step(&self) -> f64 {
        self.tier as f64
    }
    fn factor(&self) -> f64 {
        1. + self.step() * 0.25
    }
    fn table(&self, key: &str, values: &[f64]) -> Result<f64> {
        let index = self.number(key)?;
        if index.fract() != 0. || index < 0. || index >= values.len() as f64 {
            return Err(Failure::unsupported(
                format!("weapon.params.{}.{key}", self.name),
                index,
            ));
        }
        Ok(values[index as usize])
    }
}

enum Scale {
    From {
        stat: Stat,
        targets: &'static [Stat],
        ratio: f64,
        threshold: f64,
        limit: f64,
        rate: f64,
    },
    PerThousandHp {
        target: Option<Stat>,
        amount: f64,
        limit: f64,
        rate: f64,
    },
    Royal(f64),
}

pub(super) struct Passive {
    name: String,
    dependent: Vec<Scale>,
}

struct Effects<'a> {
    source: &'a str,
    p: &'a mut Panel,
    dependent: Vec<Scale>,
}

impl Effects<'_> {
    fn add(&mut self, key: Stat, amount: f64) {
        self.p.add(self.source, key, amount)
    }
    fn group(&mut self, keys: &[Stat], amount: f64) {
        for &k in keys {
            self.add(k, amount)
        }
    }
    fn convert(&mut self, stat: Stat, targets: &'static [Stat], ratio: f64) {
        self.capped(stat, targets, ratio, 0., f64::INFINITY, 1.)
    }
    fn capped(
        &mut self,
        stat: Stat,
        targets: &'static [Stat],
        ratio: f64,
        threshold: f64,
        limit: f64,
        rate: f64,
    ) {
        self.dependent.push(Scale::From {
            stat,
            targets,
            ratio,
            threshold,
            limit,
            rate,
        });
    }
}

// N unsuccessful hits have probability equal to the product of their miss
// probabilities. The expected interval between crits is the sum of that tail,
// with an infinite geometric series after the fifth stack.
fn royal_rate(current: f64, increment: f64) -> f64 {
    let mut probability = 1.;
    let mut interval = 0.;
    for stacks in 0..5 {
        interval += probability;
        probability *= 1. - (current + stacks as f64 * increment).clamp(0., 1.);
    }
    let final_rate = (current + 5. * increment).clamp(0., 1.);
    if final_rate == 0. {
        return 0.;
    }
    1. / (interval + probability / final_rate)
}

impl Passive {
    pub(super) fn is_static(&self) -> bool {
        self.dependent.is_empty()
    }

    pub(super) fn apply(&self, p: &mut Panel) -> Result<()> {
        if self.dependent.is_empty() {
            return Ok(());
        }
        for rule in &self.dependent {
            match *rule {
                Scale::From {
                    stat,
                    targets,
                    ratio,
                    threshold,
                    limit,
                    rate,
                } => {
                    let value = ((p[stat] - threshold).max(0.) * ratio).min(limit) * rate;
                    for &key in targets {
                        p.add(&self.name, key, value)
                    }
                }
                Scale::Royal(step) => {
                    let base = p[CriticalRate];
                    p.add(
                        &self.name,
                        CriticalAttacking,
                        royal_rate(base, step) - base.clamp(0., 1.),
                    );
                }
                Scale::PerThousandHp {
                    target,
                    amount,
                    limit,
                    rate,
                } => {
                    let value = ((p[HP] / 1000.).floor() * amount).min(limit) * rate;
                    if let Some(key) = target {
                        p.add(&self.name, key, value)
                    } else {
                        for &key in ALL_TYPES {
                            p.add(&self.name, key, value)
                        }
                    }
                }
            }
        }
        p.finish()
    }

    pub(super) fn prepare(
        w: &Weapon,
        kind: &str,
        owner: &str,
        element: Element,
        p: &mut Panel,
    ) -> Result<Self> {
        let name = w.name.as_str();
        let fields =
            fields::weapon_fields(name).ok_or_else(|| Failure::unsupported("weapon.name", name))?;
        let config = if fields.is_empty() {
            if w.params != "NoConfig" {
                return Err(Failure::unsupported("weapon.params", &w.params));
            }
            None
        } else {
            Some(Config::read(&w.params, name, "weapon.params", fields)?)
        };
        let r = Rule {
            name,
            owner,
            element,
            tier: (w.refine - 1) as usize,
            config,
        };
        let mut e = Effects {
            source: name,
            p,
            dependent: vec![],
        };
        if let Some((key, values)) = fields::permanent(name) {
            e.add(key, values[r.tier])
        }
        let k = r.factor();
        match name {
            "SummitShaper" | "TheUnforged" | "VortexVanquisher" | "MemoryOfDust" => e.add(
                ATKPercentage,
                0.04 * k * r.stack()? * (1. + r.number("shield_rate")?),
            ),
            "RoyalLongsword" | "RoyalGreatsword" | "RoyalSpear" | "RoyalGrimoire" | "RoyalBow" => {
                e.dependent.push(Scale::Royal(0.08 * k))
            }
            "BlackcliffLongsword"
            | "BlackcliffSlasher"
            | "BlackcliffPole"
            | "BlackcliffAgate"
            | "BlackcliffWarbow" => e.add(ATKPercentage, 0.12 * k * r.stack()?),
            "LionsRoar" | "DragonsBane" | "Rainslasher" => {
                e.add(BonusBase, (0.20 + 0.04 * r.step()) * r.rate()?)
            }
            "BloodstainedGreatsword" | "CoolSteel" | "MagicGuide" | "RavenBow" => {
                e.add(BonusBase, 0.12 * k * r.rate()?)
            }
            "SapwoodBlade" | "ForestRegalia" => e.add(ElementalMastery, 60. * k * r.rate()?),
            "TheDockhandsAssistant" | "PortablePowerSaw" => {
                e.add(ElementalMastery, 40. * k * r.stack()?)
            }
            "WanderingEvenstar" | "MakhairaAquamarine" => e.convert(
                ElementalMastery,
                &[ATKFromSecondaryConversion],
                0.24 * k * r.rate()?,
            ),
            "Akuoumaru" | "WavebreakersFin" | "MouunsMoon" => e.add(
                BonusElementalBurst,
                (r.number("energy")? * 0.0012).min(0.4) * k,
            ),
            "LithicSpear" | "LithicBlade" => {
                let count = r.number("liyue_count")?;
                e.add(ATKPercentage, (0.07 + 0.01 * r.step()) * count);
                e.add(CriticalRate, (0.03 + 0.01 * r.step()) * count);
            }
            "ProspectorsDrill" | "RangeGauge" => {
                e.add(ATKPercentage, (0.03 + 0.01 * r.step()) * r.stack()?);
                e.group(ELEMENTS, (0.07 + 0.015 * r.step()) * r.stack()?);
            }
            "Emberwell" | "EchoesOfTheHeart" | "BladeOfAtonement" => {
                if r.flag("reaction_active")? {
                    let gain = k * r.number("reaction_rate")?;
                    match name {
                        "Emberwell" => e.add(ATKPercentage, 0.16 * gain),
                        "EchoesOfTheHeart" => e.add(ElementalMastery, 60. * gain),
                        _ => e.add(ElementalMastery, 64. * gain),
                    }
                }
                if r.flag("stellar_active")? {
                    let gain = 0.16 * k * r.number("stellar_rate")?;
                    if name == "BladeOfAtonement" {
                        e.add(ATKPercentage, gain)
                    } else {
                        e.group(STELLAR, gain)
                    }
                }
            }
            _ => match kind {
                "Sword" => sword::apply(&r, &mut e)?,
                "Claymore" => claymore::apply(&r, &mut e)?,
                "Polearm" => polearm::apply(&r, &mut e)?,
                "Catalyst" => catalyst::apply(&r, &mut e)?,
                "Bow" => bow::apply(&r, &mut e)?,
                _ => return Err(Failure::unsupported("weapon.kind", kind)),
            },
        }
        Ok(Self {
            name: w.name.clone(),
            dependent: e.dependent,
        })
    }
}
