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
    interval::Interval,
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
const NORMAL_CHARGED: &[Stat] = &[BonusNormalAttack, BonusChargedAttack];
const STELLAR: &[Stat] = &[StellarSwirlBonus, EnhanceStellarSuperconduct];
const STELLAR_CD: &[Stat] = &[StellarSwirlCritDamage, StellarConductCritDamage];

struct Rule<'a> {
    name: &'a str,
    owner: &'a str,
    element: Element,
    tier: usize,
    config: Option<Config<'a>>,
    axis: Option<&'a [(&'static str, f64)]>,
}

impl Rule<'_> {
    fn number(&self, key: &str) -> Result<f64> {
        if let Some(fields) = self.axis {
            return fields
                .iter()
                .find(|(name, _)| *name == key)
                .map(|v| v.1)
                .ok_or_else(|| {
                    Failure::unsupported(
                        format!("equipment.{}.{}", self.name, key),
                        "missing timed field",
                    )
                });
        }
        self.config.as_ref().expect("configured weapon").number(key)
    }
    fn flag(&self, key: &str) -> Result<bool> {
        if self.axis.is_some() {
            return Ok(self.number(key)? != 0.);
        }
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
        target: Stat,
        amount: f64,
        limit: f64,
        rate: f64,
    },
    Royal(f64),
}

pub(super) struct Passive {
    name: String,
    dependent: Conversions,
}

/// Weapons have at most two simultaneous panel conversions (the two
/// mastery grants on the Key). Timed reads stay entirely on the stack.
#[derive(Default)]
pub(super) struct Conversions([Option<Scale>; 2]);
impl Conversions {
    fn push(&mut self, scale: Scale) {
        let slot = self
            .0
            .iter_mut()
            .find(|v| v.is_none())
            .expect("weapon conversion capacity");
        *slot = Some(scale);
    }
    pub(super) fn is_empty(&self) -> bool {
        self.0[0].is_none()
    }
}

struct Effects<'a> {
    source: &'a str,
    p: &'a mut Panel,
    dependent: Conversions,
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
pub(super) fn royal_rate(current: f64, increment: f64) -> f64 {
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
    pub(super) fn defer_royal(&mut self) {
        for effect in &mut self.dependent.0 {
            if matches!(effect, Some(Scale::Royal(_))) {
                *effect = None;
            }
        }
    }

    pub(super) fn is_static(&self) -> bool {
        self.dependent.is_empty()
    }

    pub(super) fn apply(&self, p: &mut Panel) -> Result<()> {
        self.dependent.apply(&self.name, p)
    }

    pub(super) fn conversion_inputs(&self) -> impl Iterator<Item = Stat> + '_ {
        self.dependent.0.iter().flatten().map(|rule| match rule {
            Scale::From { stat, .. } => *stat,
            Scale::PerThousandHp { .. } => HP,
            Scale::Royal(_) => CriticalRate,
        })
    }

    pub(super) fn apply_bounds(&self, lo: &mut Panel, hi: &mut Panel) -> Option<()> {
        if self.is_static() {
            return Some(());
        }
        for rule in self.dependent.0.iter().flatten() {
            let (a, x) = rule.grant(lo);
            let (b, y) = rule.grant(hi);
            if !a.is_finite() || !b.is_finite() {
                return None;
            }
            let amount = match rule {
                // Each miss probability decreases as crit increases. So
                // does the expected interval, hence its reciprocal rises.
                // The grant subtracts crit, which needs the opposite end.
                Scale::Royal(_) => {
                    Interval::new(a, b)
                        - Interval::new(lo[CriticalRate], hi[CriticalRate]).clamp(0., 1.)
                }
                // Floor, thresholds and caps are monotone. Signed ratios
                // and uptimes can reverse the direction, never the extrema.
                Scale::From { .. } | Scale::PerThousandHp { .. } => {
                    Interval::point(x).hull(Interval::point(y))
                }
            };
            if !amount.finite() {
                return None;
            }
            for &stat in rule.targets() {
                lo.add(&self.name, stat, amount.lo);
                hi.add(&self.name, stat, amount.hi);
            }
        }
        lo.finish().ok()?;
        hi.finish().ok()
    }
}

impl Scale {
    fn targets(&self) -> &[Stat] {
        match self {
            Self::From { targets, .. } => targets,
            Self::PerThousandHp { target, .. } => std::slice::from_ref(target),
            Self::Royal(_) => &[CriticalAttacking],
        }
    }

    /// The first value is the intermediate before a cap or subtraction.
    /// Interval certification also needs it to rule out hidden overflow.
    fn grant(&self, p: &Panel) -> (f64, f64) {
        match *self {
            Self::From {
                stat,
                ratio,
                threshold,
                limit,
                rate,
                ..
            } => {
                let raw = (p[stat] - threshold).max(0.) * ratio;
                (raw, raw.min(limit) * rate)
            }
            Self::PerThousandHp {
                amount,
                limit,
                rate,
                ..
            } => {
                let raw = (p[HP] / 1000.).floor() * amount;
                (raw, raw.min(limit) * rate)
            }
            Self::Royal(step) => {
                let base = p[CriticalRate];
                let raw = royal_rate(base, step);
                (raw, raw - base.clamp(0., 1.))
            }
        }
    }
}

impl Conversions {
    pub(super) fn apply(&self, name: &str, p: &mut Panel) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        for rule in self.0.iter().flatten() {
            let (_, value) = rule.grant(p);
            for &key in rule.targets() {
                p.add(name, key, value)
            }
        }
        p.finish()
    }
}

impl Passive {
    pub(super) fn timed() -> Self {
        Self {
            name: String::new(),
            dependent: Conversions::default(),
        }
    }

    pub(super) fn resolve(
        w: &Weapon,
        kind: &str,
        owner: &str,
        element: Element,
        p: &mut Panel,
        axis: &[(&'static str, f64)],
    ) -> Result<Conversions> {
        Self::effects(
            Rule {
                name: &w.name,
                owner,
                element,
                tier: (w.refine - 1) as usize,
                config: None,
                axis: Some(axis),
            },
            kind,
            p,
        )
    }
    pub(super) fn prepare(
        w: &Weapon,
        kind: &str,
        owner: &str,
        element: Element,
        p: &mut Panel,
        shared: &mut crate::buffs::SharedSets,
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
            axis: None,
        };
        if matches!(name, "FreedomSworn" | "SongOfBrokenPines" | "ElegyOfTheEnd") {
            shared.movement(p, name, name, r.factor() * r.rate()?);
        }
        Ok(Self {
            name: w.name.clone(),
            dependent: Self::effects(r, kind, p)?,
        })
    }

    fn effects(r: Rule<'_>, kind: &str, p: &mut Panel) -> Result<Conversions> {
        let name = r.name;
        let mut e = Effects {
            source: name,
            p,
            dependent: Conversions::default(),
        };
        if let Some((key, values)) = fields::permanent(name) {
            e.add(key, values[r.tier])
        }
        let k = r.factor();
        match name {
            // Party effects are shared in prepare or granted on the timeline.
            "FreedomSworn" | "SongOfBrokenPines" | "ElegyOfTheEnd" => (),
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
        Ok(e.dependent)
    }
}
