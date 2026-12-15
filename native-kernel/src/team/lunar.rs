use super::Plan;
use crate::{
    panel::{Panel, Stat::*},
    rotation::{catalog, Segment},
    skills::lunar::{MOON_ASCENSION, PARTY_GEO, PARTY_LUNAR, SONG_GEO, SONG_LUNAR},
    special::Modifiers,
    timeline::{Element, Position, Time},
    Result,
};

pub(super) fn modifiers(p: &Panel) -> Modifiers {
    let (rate, damage) = p.attack_crit(Element::Geo);
    Modifiers {
        mastery: p[ReactionMastery],
        base_bonus: p[EnhanceMoonCrystallizeBase],
        reaction_bonus: p[EnhanceMoonCrystallize] + p[EnhanceMoonReaction],
        multiplier: 1. + p[MoonReactionDamageMultiplier],
        flat: p[ExtraDmgMoonCrystallize],
        elevation: p[ElevateMoonCrystallize],
        critical_rate: rate + p[CriticalMoonReaction],
        critical_damage: damage + p[CriticalDamageMoonReaction],
    }
}

impl Plan<'_> {
    fn madness(&self, at: Position) -> usize {
        let mut stacks = 0;
        let mut next = at;
        for w in self
            .compiled
            .windows
            .iter()
            .rev()
            .filter(|w| w.key == "月诱" && w.start <= at)
        {
            if !w.covers(next) {
                break;
            }
            stacks += 1;
            if stacks == 3 {
                break;
            }
            next = w.start;
        }
        stacks
    }

    pub(super) fn lunar_panels(&self, p: &mut [Panel; 4], at: Position) -> Result<()> {
        let active = self.compiled.active_at(at);
        let live = |key| self.compiled.covered(key, at);
        let party = &self.team.rotation.characters;
        if let Some(i) = self.role("Illuga") {
            let c = &party[i];
            if live("执灯之誓") {
                for (role, stats) in p.iter_mut().enumerate() {
                    if role == i {
                        continue;
                    }
                    stats.add(
                        "Illuga",
                        CriticalGeo,
                        if c.constellation >= 6 { 0.1 } else { 0.05 },
                    );
                    stats.add(
                        "Illuga",
                        CriticalDamageGeo,
                        if c.constellation >= 6 { 0.3 } else { 0.1 },
                    );
                    if self.full_moon {
                        stats.add(
                            "Illuga",
                            ElementalMastery,
                            if c.constellation >= 6 { 80. } else { 50. },
                        );
                    }
                }
            }
            if c.constellation >= 4 && live("夜莺之歌") {
                p[active].add("Illuga", DEFFixed, 200.);
            }
        }
        if let Some(i) = self.role("Linnea") {
            if live("莉奈娅·四命") {
                p[i].add("Linnea", DEFPercentage, 0.25);
                p[active].add("Linnea", DEFPercentage, 0.25);
            }
        }
        if let Some(i) = self.role("Columbina") {
            p[i].add("Columbina", CriticalRate, 0.05 * self.madness(at) as f64);
            if live("哥伦比娅·二命") {
                p[i].add("Columbina", HPPercentage, 0.4);
            }
        }
        for member in p.iter_mut() {
            member.finish()?;
        }
        // Attack-stage transfers all read the same base-stage panels.
        if let Some(i) = self.role("Linnea").filter(|&i| party[i].talent2()) {
            let recipient = if catalog()[&party[active].name].moonsign {
                active
            } else {
                i
            };
            let mastery = 0.05 * p[i][DEF];
            p[recipient].add("Linnea", ElementalMasteryExtra, mastery);
            p[recipient].finish()?;
        }
        if let Some(i) = self
            .role("Columbina")
            .filter(|_| self.full_moon && live("哥伦比娅·二命"))
        {
            let defense = 0.01 * p[i][HP];
            p[active].add("Columbina", DEFFixed, defense);
            p[active].finish()?;
        }
        Ok(())
    }

    pub(super) fn lunar_hit(
        &self,
        p: &mut Panel,
        sources: &[Panel; 4],
        role: usize,
        at: Position,
        impact: Position,
        s: Option<&Segment>,
        target: usize,
        element: Element,
        lunar: bool,
    ) {
        let live = |key| self.compiled.covered(key, at);
        let party = &self.team.rotation.characters;
        if let Some(i) = self
            .role("Illuga")
            .filter(|_| s.is_some_and(|s| s.quills.get(target) == Some(&true)))
        {
            let c = &party[i];
            let count = if c.talent2() {
                self.elements
                    .iter()
                    .filter(|&&e| matches!(e, Element::Geo | Element::Hydro))
                    .count()
                    - 1
            } else {
                0
            };
            let (attr, ratio) = if lunar {
                (
                    ExtraDmgDirectMoonCrystallize,
                    SONG_LUNAR[c.skill3] + PARTY_LUNAR[count],
                )
            } else {
                (ExtraDmgGeo, SONG_GEO[c.skill3] + PARTY_GEO[count])
            };
            p.add("Illuga", attr, ratio * sources[i][ReactionMastery]);
        }
        if let Some(i) = self.role("Linnea") {
            let c = &party[i];
            if c.constellation >= 2 && matches!(self.elements[role], Element::Hydro | Element::Geo)
            {
                if live("莉奈娅·二命") {
                    p.add("Linnea", CriticalDamage, 0.4);
                }
                if role == i && s.is_some_and(|s| s.index == 10) {
                    p.add("Linnea", CriticalDamage, 1.5);
                }
            }
            if element == Element::Geo && c.talent1() && self.compiled.covered("露米", impact) {
                p.add(
                    "Linnea",
                    ResMinusGeo,
                    if self.full_moon { 0.3 } else { 0.15 },
                );
            }
            if lunar {
                let defense = sources[i][DEF];
                p.add(
                    "Linnea",
                    EnhanceMoonCrystallizeBase,
                    (0.00007 * defense).min(0.14),
                );
                if let Some(&ratio) = s.and_then(|s| s.catalog_ratio.get(target)) {
                    p.add("Linnea", ExtraDmgDirectMoonCrystallize, ratio * defense);
                }
                if c.constellation >= 6 && self.full_moon {
                    p.add("Linnea", ElevateMoonCrystallize, 0.25);
                }
            }
        }
        if let Some(i) = self.role("Columbina") {
            let c = &party[i];
            if live("哥伦比娅·六命") && matches!(element, Element::Geo | Element::Hydro) {
                p.add("Columbina", CriticalDamage, 0.8);
            }
            if lunar {
                let hp = sources[i][HP];
                p.add(
                    "Columbina",
                    EnhanceMoonCrystallizeBase,
                    (hp * 0.000002).min(0.07),
                );
                if live("月之领域") {
                    p.add(
                        "Columbina",
                        EnhanceMoonReaction,
                        0.13 + 0.03 * c.skill3 as f64,
                    );
                }
                if role != i {
                    p.add(
                        "Columbina",
                        ElevateMoonCrystallize,
                        MOON_ASCENSION[c.constellation as usize],
                    );
                }
                if role == i && s.is_some_and(|s| s.state["columbinaC4"] == true) {
                    p.add("Columbina", ExtraDmgDirectMoonCrystallize, hp * 0.125);
                }
            }
        }
        if let Some(i) = self.role("Zibai").filter(|_| lunar) {
            p.add(
                "Zibai",
                EnhanceMoonCrystallizeBase,
                (0.00007 * sources[i][DEF]).min(0.14),
            );
            let phase = s
                .filter(|_| role == i)
                .and_then(|s| s.params["Zibai"]["interval_mode"].as_bool())
                .unwrap_or_else(|| live("月转时隙"));
            if party[i].constellation >= 2 && phase {
                p.add("Zibai", EnhanceMoonCrystallize, 0.3);
            }
            // Direct hits bind their own excess in the skill. A cage reads
            // Zibai's current C6 state from the projectile launch instead.
            if role == i && s.is_none() && party[i].constellation >= 6 {
                let excess = if live("zibai.cycle") {
                    30.
                } else {
                    self.compiled
                        .resources
                        .iter()
                        .rev()
                        .find(|r| {
                            r.role == i
                                && r.resource == "时隙浮光"
                                && r.enabled
                                && r.at < at
                                && at.time < r.at.time + Time::ms(3000)
                        })
                        .map_or(0., |r| (r.before - 70.).max(0.))
                };
                p.add("Zibai", ElevateMoonCrystallize, 0.016 * excess);
            }
        }
    }
}
