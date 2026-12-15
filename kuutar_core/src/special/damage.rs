use super::{Impact, ImpactKind, Shot};
use crate::{
    reaction::{level_base, resistance},
    timeline::{Element, Position},
};
use serde::{Deserialize, Serialize};

/// A direct hit belongs to the character using the skill, even if it causes
/// an elemental application that also creates a separate reaction event.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DirectKind {
    LunarCrystallize,
    LunarCharged,
    LunarBloom,
    StellarConduct { coefficient: f64 },
    StellarSwirl { coefficient: f64 },
}

impl DirectKind {
    pub(crate) fn coefficient(self) -> f64 {
        match self {
            Self::LunarCrystallize => 1.6,
            Self::LunarCharged => 3.0,
            Self::LunarBloom => 1.0,
            Self::StellarConduct { coefficient } | Self::StellarSwirl { coefficient } => {
                coefficient
            }
        }
    }
}

/// Applicable bonuses for one damage owner. Rates are fractions. `multiplier`
/// is the final dedicated multiplier (1 = unchanged), excluding ordinary DMG.
#[derive(Debug, Copy, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modifiers {
    pub mastery: f64,
    pub base_bonus: f64,
    pub reaction_bonus: f64,
    pub multiplier: f64,
    pub flat: f64,
    pub elevation: f64,
    pub critical_rate: f64,
    pub critical_damage: f64,
}

#[derive(Debug, Copy, Clone, PartialEq, Serialize)]
pub struct Damage {
    pub non_critical: f64,
    pub critical: f64,
    pub expectation: f64,
}

impl Damage {
    const ZERO: Self = Self {
        non_critical: 0.0,
        critical: 0.0,
        expectation: 0.0,
    };
}

/// `base` includes the scaling stat and skill ratio. Enemy resistance is
/// read at impact. The additive term is elevated along with the main body.
pub fn direct_damage(
    kind: DirectKind,
    base: f64,
    modifiers: Modifiers,
    enemy_resistance: f64,
) -> Damage {
    direct_damage_with_base_addend(kind, base, 0.0, modifiers, enemy_resistance)
}

/// Ice Condensation adds ATK after the Conduct coefficient and before
/// mastery and base bonuses. Support flats still use Modifiers::flat.
pub(crate) fn direct_damage_with_base_addend(
    kind: DirectKind,
    base: f64,
    addend: f64,
    modifiers: Modifiers,
    enemy_resistance: f64,
) -> Damage {
    damage(
        base * kind.coefficient() + addend,
        modifiers,
        enemy_resistance,
    )
}

fn damage(base: f64, stats: Modifiers, enemy_resistance: f64) -> Damage {
    let bonus = stats.reaction_bonus + 6.0 * stats.mastery / (2000.0 + stats.mastery);
    let body = base * (1.0 + stats.base_bonus) * (1.0 + bonus) * stats.multiplier;
    let amount = (body + stats.flat) * (1.0 + stats.elevation) * resistance(enemy_resistance);
    Damage {
        non_critical: amount,
        critical: amount * (1.0 + stats.critical_damage),
        expectation: amount * (1.0 + stats.critical_rate.clamp(0.0, 1.0) * stats.critical_damage),
    }
}

/// The stable actor id breaks equal-damage ties independently of party order.
#[derive(Debug, Copy, Clone)]
pub struct Contributor<'a> {
    pub actor_id: &'a str,
    pub level: u8,
    /// Source DEF at the same snapshot, used by Linnea's catalogue.
    pub defense: f64,
    pub modifiers: Modifiers,
}

#[derive(Debug, Copy, Clone, PartialEq, Serialize)]
pub struct Contribution {
    pub role: usize,
    pub target: usize,
    pub damage: Damage,
}

impl Impact {
    /// Read the damage owner's stats at launch (or vortex resolution) and the
    /// target's resistance at impact. Each target has its own ranking.
    pub fn contributions<'a>(
        &self,
        targets: &[usize],
        at: Position,
        panel: impl FnMut(usize, usize, Position) -> Contributor<'a>,
        live_resistance: impl FnMut(usize, usize, Element, Position) -> f64,
    ) -> Vec<Contribution> {
        self.contributions_with(
            targets,
            at,
            panel,
            live_resistance,
            #[cfg(feature = "numeric")]
            None,
        )
    }

    pub(crate) fn contributions_with<'a>(
        &self,
        targets: &[usize],
        at: Position,
        mut panel: impl FnMut(usize, usize, Position) -> Contributor<'a>,
        mut live_resistance: impl FnMut(usize, usize, Element, Position) -> f64,
        #[cfg(feature = "numeric")] mut path: Option<&mut crate::numeric::Path>,
    ) -> Vec<Contribution> {
        let element = self.element();
        let mut output = Vec::with_capacity(targets.len() * self.contributors.len());
        for &target in targets {
            let mut members: Vec<_> = self
                .contributors
                .iter()
                .map(|&role| (role, panel(role, target, self.snapshot)))
                .collect();
            members.sort_by_key(|(_, member)| member.actor_id);
            let single = [Shot {
                weight: if self.domain_double { 1.33 } else { 1.0 },
                defense_ratio: [0.0; 4],
            }];
            let (defense, shots) = if let Some(catalog) = &self.catalog {
                let source = members
                    .iter()
                    .find(|(role, _)| *role == catalog.owner)
                    .map_or_else(
                        || panel(catalog.owner, target, self.snapshot),
                        |(_, member)| *member,
                    );
                (source.defense, catalog.shots.as_slice())
            } else {
                (0.0, single.as_slice())
            };
            let resistances: Vec<_> = members
                .iter()
                .map(|&(role, _)| live_resistance(role, target, element, at))
                .collect();
            let operands = |shot: &Shot, role: usize, member: Contributor<'_>| {
                let mut stats = member.modifiers;
                if self.kind != ImpactKind::Harmony {
                    // The dedicated direct stellar multiplier does not apply
                    // to the reaction's wind hit or the vortex explosion.
                    stats.multiplier = 1.0;
                }
                stats.flat += shot.defense_ratio[role] * defense;
                (level_base(member.level), stats)
            };
            #[cfg(feature = "numeric")]
            if let Some(out) = path.as_deref_mut() {
                use crate::numeric::{Event, Factors, Term};
                if members.is_empty() {
                    continue;
                }
                out.events.push(Event {
                    at,
                    target,
                    offset: out.terms.len(),
                    members: members.len(),
                    shots: shots.len(),
                });
                for shot in shots {
                    for (&(role, member), &resistance) in members.iter().zip(&resistances) {
                        let (base, stats) = operands(shot, role, member);
                        let factors = Factors::Special {
                            base,
                            stats,
                            coefficient: self.coefficient,
                            addend: 0.,
                            resistance,
                        };
                        out.terms.push(Term {
                            role,
                            weight: shot.weight,
                            factors,
                        });
                    }
                }
                continue;
            }
            let mut totals = vec![Damage::ZERO; members.len()];
            let mut rolls = Vec::with_capacity(members.len());
            for shot in shots {
                rolls.clear();
                for (&(role, member), &res) in members.iter().zip(&resistances) {
                    let (level, stats) = operands(shot, role, member);
                    rolls.push((
                        damage(level * self.coefficient, stats, res),
                        stats.critical_rate.clamp(0.0, 1.0),
                    ));
                }
                rank(&rolls, shot.weight, &mut totals);
            }
            for ((role, _), damage) in members.into_iter().zip(totals) {
                output.push(Contribution {
                    role,
                    target,
                    damage,
                });
            }
        }
        output
    }
}

/// Independent crit rolls change rank. Weight each roll before summing its
/// probability. All-normal and all-critical are separate diagnostic results.
fn rank(rolls: &[(Damage, f64)], weight: f64, output: &mut [Damage]) {
    let outcomes = 1 << rolls.len();
    for mask in 0..outcomes {
        let mut probability = 1.0;
        let mut values = [0.0; 4];
        for (i, &(amount, rate)) in rolls.iter().enumerate() {
            values[i] = if mask & (1 << i) == 0 {
                probability *= 1.0 - rate;
                amount.non_critical
            } else {
                probability *= rate;
                amount.critical
            };
        }
        let mut indices = [0, 1, 2, 3];
        indices[..rolls.len()].sort_by(|&a, &b| values[b].total_cmp(&values[a]));
        for (i, &member) in indices[..rolls.len()].iter().enumerate() {
            let value = values[member] * [0.6, 0.3, 0.05, 0.05][i] * weight;
            if mask == 0 {
                output[member].non_critical += value;
            }
            if mask == outcomes - 1 {
                output[member].critical += value;
            }
            output[member].expectation += value * probability;
        }
    }
}
