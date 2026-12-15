use super::{Health, Plan};
use crate::{
    panel::{Panel, Stat::*},
    rotation::Segment,
    timeline::{Element, Event, Position, Time},
    Result,
};

fn cold(element: Element) -> bool {
    matches!(element, Element::Hydro | Element::Cryo)
}

impl Plan<'_> {
    pub(super) fn skirk_bonus(&self, s: &Segment) -> f64 {
        if !self.team.rotation.characters[s.role].talent2() {
            return 0.;
        }
        let n = self.crossing(s.role, s.at);
        if s.state["skirkBurst"] == true {
            [0., 0.05, 0.15, 0.6][n]
        } else if s.category == "normal" && (s.state["sevenPhase"] == true || s.state["c6"] == true)
        {
            [0., 0.1, 0.2, 0.7][n]
        } else {
            0.
        }
    }

    pub(super) fn song_reduction(&self, role: usize) -> f64 {
        const REDUCTION: [f64; 15] = [
            0.165, 0.18, 0.195, 0.21, 0.225, 0.24, 0.255, 0.27, 0.285, 0.3, 0.318, 0.336, 0.354,
            0.372, 0.39,
        ];
        REDUCTION[self.team.rotation.team_skill2(role, &self.elements)]
    }
    fn crossing(&self, role: usize, at: Position) -> usize {
        let mut seen = [false; 4];
        for hit in self.compiled.segments.iter().rev() {
            if hit.at.time + Time::ms(20000) <= at.time {
                break;
            }
            if hit.at <= at
                && role != hit.role
                && cold(hit.element)
                && hit.element == self.elements[hit.role]
            {
                seen[hit.role] = true;
            }
        }
        seen.into_iter().filter(|v| *v).count()
    }

    pub(super) fn freeze_panels(&self, p: &mut [Panel; 4], at: Position, hp: Health) {
        let live = |key| self.compiled.covered(key, at);
        let party = &self.team.rotation.characters;
        if let Some(i) = self.role("Furina") {
            p[i].add("Furina", HPPercentage, 0.0035 * hp.overflow);
        }
        if let Some(i) = self.role("Vodyanitsa") {
            let count = hp.song_stacks.iter().filter(|&&t| t > at.time).count();
            p[i].add("Vodyanitsa", HPPercentage, 0.2 * count as f64);
        }
        if let Some(i) = self.role("Skirk") {
            let c = &party[i];
            if c.constellation >= 2 && live("skirkC2") {
                p[i].add("Skirk", ATKPercentage, 0.7);
            }
            if c.constellation >= 4 && c.talent2() {
                p[i].add(
                    "Skirk",
                    ATKPercentage,
                    [0., 0.1, 0.2, 0.4][self.crossing(i, at)],
                );
            }
        }
        if live("monaC2") {
            for member in p.iter_mut() {
                member.add("Mona", ElementalMastery, 80.);
            }
        }
    }

    pub(super) fn song_transfer(&self, p: &mut [Panel; 4], at: Position) -> Result<()> {
        if let Some(i) = self
            .role("Vodyanitsa")
            .filter(|_| self.compiled.covered("vodyanitsa.c1", at))
        {
            let value = p[i][HP] * 0.008;
            for member in p.iter_mut() {
                member.add("Vodyanitsa", ATKFixed, value);
                member.finish()?;
            }
        }
        Ok(())
    }

    pub(super) fn freeze_hit(
        &self,
        p: &mut Panel,
        sources: &[Panel; 4],
        s: &Segment,
        e: &Event,
        j: usize,
        hp: Health,
    ) {
        let party = &self.team.rotation.characters;
        let live = |key| self.compiled.covered(key, s.at);
        if let Some(i) = self.role("Furina") {
            p.add(
                "Furina",
                BonusBase,
                hp.fanfare * (0.0007 + 0.0002 * party[i].skill3 as f64),
            );
        }
        if let Some(i) = self.role("Mona") {
            if party[i].constellation >= 4 && e.before[j].omen_bonus > 0. {
                p.add("Mona", CriticalRate, 0.15);
                if s.role == i {
                    p.add("Mona", CriticalDamage, 0.15);
                }
            }
        }
        if let Some(i) = self.role("Escoffier") {
            if cold(s.element) && live("escoffier.a4") {
                let n = self.elements.iter().filter(|&&x| cold(x)).count();
                p.add("Escoffier", ResMinusBase, [0., 0.05, 0.1, 0.15, 0.55][n]);
            }
            if s.element == Element::Cryo && live("escoffier.c1") {
                p.add("Escoffier", CriticalDamage, 0.6);
            }
            if s.state["escoTargets"]
                .as_u64()
                .is_some_and(|n| n > j as u64)
            {
                p.add("Escoffier", ExtraDmgBase, 2.4 * sources[i][ATK]);
            }
        }
        if let Some(i) = self.role("Vodyanitsa") {
            let c = &party[i];
            let state = e.special_before.as_ref();
            if cold(s.element) {
                if live("vodyanitsa.skill.resistance") {
                    p.add("Vodyanitsa", ResMinusBase, self.song_reduction(i));
                }
                if c.constellation >= 6 && live("vodySong") {
                    p.add("Vodyanitsa", BonusBase, 0.6);
                }
                if live("vodyanitsa.c2")
                    && (c.constellation >= 6 || e.active == s.role)
                    && !state.is_some_and(|v| v.wandering_active)
                {
                    p.add("Vodyanitsa", CriticalDamage, 0.5);
                }
                if s.state["vodyTargets"]
                    .as_u64()
                    .is_some_and(|n| n > j as u64)
                {
                    p.add(
                        "Vodyanitsa",
                        ExtraDmgBase,
                        ((sources[i][HP] - 40000.) * 0.14).clamp(0., 3500.),
                    );
                }
            }
            if s.element == Element::Anemo && state.is_some_and(|v| v.wandering_anemo_shred) {
                p.add("Vodyanitsa", ResMinusBase, 0.35);
            }
        }
        let c = &party[s.role];
        if c.name == "Skirk" {
            p.add("Skirk", IndependentBaseMultiplier, self.skirk_bonus(s));
            if s.state["qBonus"] == true {
                let level = (c.skill3 + 1) as f64;
                let tiers = [
                    0.03 + 0.005 * level,
                    0.06 + 0.006 * level,
                    0.08 + 0.008 * level,
                    0.1 + 0.01 * level,
                ];
                p.add(
                    "Skirk",
                    BonusBase,
                    tiers[s.state["qRifts"].as_u64().unwrap() as usize],
                );
            }
        }
    }
}
