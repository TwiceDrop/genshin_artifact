//! Ordinary, owner-specific reaction results. The DSL binds one field before a
//! search and evaluates it from each candidate's own panel. No skill is needed.
use crate::{
    equipment::Loadout,
    error::finite,
    hit::mastery_ratio,
    input::Input,
    interval::Interval,
    panel::{
        elements, pieces, Panel,
        Stat::{self, *},
    },
    reaction::{crystallize_base, level_base, resistance},
    timeline::Element::{self, *},
    Failure, Result,
};
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Effect {
    Swirl(Stat),
    Ordinary(Stat),
    Seed(Stat),
    Burning,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Formula {
    Damage {
        resistance: f64,
        shred: Stat,
        effect: Effect,
    },
    Shield,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Transform {
    field: &'static str,
    base: f64,
    formula: Formula,
}

#[derive(Clone, Copy)]
enum Rule {
    Damage(Element, f64, Effect),
    Crystallize,
}

// This is the entire public catalogue. Character-owned direct star and lunar
// skills use the ordinary skill resolver. None is an independent reaction here.
const FIELDS: [(&str, Rule); 13] = [
    (
        "swirl_cryo",
        Rule::Damage(Cryo, 0.6, Effect::Swirl(EnhanceSwirlCryo)),
    ),
    (
        "swirl_hydro",
        Rule::Damage(Hydro, 0.6, Effect::Swirl(EnhanceSwirlHydro)),
    ),
    (
        "swirl_pyro",
        Rule::Damage(Pyro, 0.6, Effect::Swirl(EnhanceSwirlPyro)),
    ),
    (
        "swirl_electro",
        Rule::Damage(Electro, 0.6, Effect::Swirl(EnhanceSwirlElectro)),
    ),
    (
        "overload",
        Rule::Damage(Pyro, 2.75, Effect::Ordinary(EnhanceOverload)),
    ),
    (
        "electro_charged",
        Rule::Damage(Electro, 2., Effect::Ordinary(EnhanceElectroCharged)),
    ),
    (
        "shatter",
        Rule::Damage(Physical, 3., Effect::Ordinary(EnhanceShatter)),
    ),
    (
        "superconduct",
        Rule::Damage(Cryo, 1.5, Effect::Ordinary(EnhanceSuperconduct)),
    ),
    (
        "bloom",
        Rule::Damage(Dendro, 2., Effect::Seed(EnhanceBloom)),
    ),
    (
        "hyperbloom",
        Rule::Damage(Dendro, 3., Effect::Seed(EnhanceHyperbloom)),
    ),
    (
        "burgeon",
        Rule::Damage(Dendro, 3., Effect::Seed(EnhanceBurgeon)),
    ),
    ("burning", Rule::Damage(Pyro, 0.25, Effect::Burning)),
    ("crystallize", Rule::Crystallize),
];

impl Transform {
    fn bind(input: &Input, field: &'static str, rule: Rule) -> Self {
        let level = input.character.level;
        let (base, formula) = match rule {
            Rule::Crystallize => (crystallize_base(level), Formula::Shield),
            Rule::Damage(element, ratio, effect) => (
                level_base(level) * ratio,
                Formula::Damage {
                    resistance: input.resistance(element),
                    shred: elements(element).1,
                    effect,
                },
            ),
        };
        Self {
            field,
            base,
            formula,
        }
    }

    pub(crate) fn prepare(input: &Input, field: &str) -> Result<Self> {
        let field = if field == "super_conduct" {
            "superconduct"
        } else {
            field
        };
        let Some(&(field, rule)) = FIELDS.iter().find(|(name, _)| *name == field) else {
            return Err(match field {
                "moonfall" | "moonelectro" | "mooncrystallize" | "stellarconduct"
                | "stellarswirl_anemo" | "stellarswirl_cryo" => Failure::new(
                    "input",
                    "transformative",
                    format!("独立星／月反应计算已移除：{field}"),
                ),
                _ => Failure::unsupported("transformative", field),
            });
        };
        Ok(Self::bind(input, field, rule))
    }

    pub(crate) fn calculate(&self, p: &Panel) -> Result<f64> {
        let em = p[ReactionMastery];
        let result = match self.formula {
            Formula::Shield => self.base * (1. + 40. * em / (9. * (1400. + em))),
            Formula::Damage {
                resistance: target,
                shred,
                effect,
            } => {
                let mastery = 16. * em / (2000. + em);
                let (bonus, flat, expected) = match effect {
                    Effect::Ordinary(key) => (p[key], 0., 1.),
                    Effect::Swirl(key) => (
                        p[EnhanceSwirl] + p[key],
                        p[SwirlExtraDmg],
                        1. + p[SwirlExpectedBonus],
                    ),
                    Effect::Burning => (
                        p[EnhanceBurning],
                        0.,
                        1. + p[NahidaReactionCritRate].clamp(0., 1.),
                    ),
                    Effect::Seed(key) => {
                        let marked = p[NahidaReactionCritRate];
                        let rate = (p[BloomFamilyCritRate] + marked).clamp(0., 1.);
                        let damage =
                            p[BloomFamilyCritDamage].max(if marked > 0. { 1. } else { 0. });
                        (p[key], p[BloomFamilyFlat], 1. + rate * damage)
                    }
                };
                let body = self.base * (1. + mastery + bonus);
                (body + flat) * resistance(target - p[ResMinusBase] - p[shred]) * expected
                    * (1. + p[FinalDamageMultiplier])
            }
        };
        finite("transformative", self.field, result)
    }

    pub(crate) fn damage_inputs(&self, add: &mut impl FnMut(Stat)) {
        // Other reaction stats come from the fixed set, buffs or conversions.
        add(ReactionMastery);
    }

    /// Enclose each operation in calculate, including the rounded division.
    /// Evaluating just the two mastery endpoints can miss an interior score.
    pub(crate) fn range(&self, lo: &Panel, hi: &Panel) -> Option<(f64, f64)> {
        let stat = |key| Interval::new(lo[key], hi[key]);
        let em = stat(ReactionMastery);
        let result = match self.formula {
            Formula::Shield => self.base * (1. + mastery_ratio(em, 40., 9., 1400.)),
            Formula::Damage {
                resistance: target,
                shred,
                effect,
            } => {
                let mastery = mastery_ratio(em, 16., 1., 2000.);
                let zero = Interval::point(0.);
                let one = Interval::point(1.);
                let (bonus, flat, expected) = match effect {
                    Effect::Ordinary(key) => (stat(key), zero, one),
                    Effect::Swirl(key) => (
                        stat(EnhanceSwirl) + stat(key),
                        stat(SwirlExtraDmg),
                        1. + stat(SwirlExpectedBonus),
                    ),
                    Effect::Burning => (
                        stat(EnhanceBurning),
                        zero,
                        1. + stat(NahidaReactionCritRate).clamp(0., 1.),
                    ),
                    Effect::Seed(key) => {
                        let marked = stat(NahidaReactionCritRate);
                        let rate = (stat(BloomFamilyCritRate) + marked).clamp(0., 1.);
                        let floor = |x: f64| if x > 0. { 1. } else { 0. };
                        let damage = stat(BloomFamilyCritDamage)
                            .max(Interval::new(floor(marked.lo), floor(marked.hi)));
                        (stat(key), stat(BloomFamilyFlat), 1. + rate * damage)
                    }
                };
                // Resistance is decreasing across both breakpoints, 0 and 0.75.
                let res = target - stat(ResMinusBase) - stat(shred);
                let factor = Interval::new(resistance(res.hi), resistance(res.lo));
                (self.base * (1. + mastery + bonus) + flat) * factor * expected
                    * (1. + stat(FinalDamageMultiplier))
            }
        };
        result.finite().then_some((result.lo, result.hi))
    }
}

pub(crate) fn evaluate(input: &Input) -> Result<Value> {
    let gear = pieces(&input.artifacts)?;
    let p = Loadout::prepare(input, false)?.equip(&gear.iter().collect::<Vec<_>>(), None)?;
    with_panel(input, &p)
}

pub(crate) fn with_panel(input: &Input, p: &Panel) -> Result<Value> {
    let mut out = Map::new();
    for (field, rule) in FIELDS {
        let value = Transform::bind(input, field, rule).calculate(p)?;
        out.insert(field.into(), Value::from(value));
    }
    Ok(Value::Object(out))
}
