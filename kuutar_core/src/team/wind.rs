use super::{Health, Plan};
use crate::{
    panel::{Panel, Stat::*},
    rotation::Segment,
    special::{ImpactKind, Modifiers, SpecialState},
    timeline::{Element, Event, Position},
    Result,
};
use serde_json::{json, Value};

pub(super) fn neutral(name: &str) -> Value {
    match name {
        "Vesna" => {
            json!({"Vesna":{"stance":false,"radiance":false,"disciplinary_stacks":0,"anemo_cryo_count":1,"other_count":0}})
        }
        "Sucrose" => json!("NoConfig"),
        "Faruzan" => json!({"Faruzan":{"q_ratio":0}}),
        _ => unreachable!("wind role"),
    }
}

pub(super) fn modifiers(p: &Panel, element: Element) -> Modifiers {
    let (rate, damage) = p.attack_crit(element);
    Modifiers {
        mastery: p[ReactionMastery],
        base_bonus: p[StellarSwirlBaseBonus],
        reaction_bonus: p[StellarSwirlBonus],
        multiplier: 1.,
        flat: p[StellarSwirlFlat],
        elevation: p[StellarSwirlElevation],
        critical_rate: rate + p[StellarSwirlCritRate],
        critical_damage: damage + p[StellarSwirlCritDamage],
    }
}

impl Plan<'_> {
    pub(super) fn wind_panels(&self, p: &mut [Panel; 4], at: Position) {
        let party = &self.team.rotation.characters;
        let live = |key: &str| self.compiled.covered(key, at);
        if let Some(i) = self.role("Vesna") {
            let c = &party[i];
            let stance = live("vesna.stance");
            let count = self
                .compiled
                .windows
                .iter()
                .filter(|w| w.key == "vesna.discipline" && w.covers(at))
                .count();
            if c.talent2()
                && self
                    .compiled
                    .special_at(at)
                    .is_some_and(|s| s.swirl_radiance)
            {
                let allies = self
                    .elements
                    .iter()
                    .filter(|&&e| matches!(e, Element::Anemo | Element::Cryo))
                    .count() as f64;
                let scale = if c.constellation >= 4 { 3. } else { 1. };
                p[i].add("Vesna", ATKPercentage, 0.06 * allies * scale);
                p[i].add("Vesna", ElementalMastery, 25. * (4. - allies) * scale);
            }
            if c.constellation >= 1 && stance {
                p[i].add("Vesna", StellarSwirlBonus, 0.2);
            }
            if c.constellation >= 2 && count == 6 {
                p[i].add("Vesna", ATKPercentage, 0.4);
            }
        }
        if let Some(i) = self.role("Sucrose") {
            for (r, member) in p.iter_mut().enumerate() {
                if i != r && live(&format!("sucrose.a1/{:?}", self.elements[r])) {
                    member.add("Sucrose", ElementalMastery, 50.);
                }
                if party[i].constellation >= 6 {
                    for (element, bonus) in [
                        (Element::Cryo, CryoBonus),
                        (Element::Hydro, HydroBonus),
                        (Element::Electro, ElectroBonus),
                    ] {
                        if live(&format!("sucrose.absorbed/{element:?}")) {
                            member.add("Sucrose", bonus, 0.2);
                        }
                    }
                }
            }
        }
    }
    pub(super) fn sucrose_share(
        &self,
        base: &[Panel; 4],
        p: &mut [Panel; 4],
        at: Position,
        hp: Health,
    ) -> Result<()> {
        if let Some(w) = self
            .compiled
            .windows
            .iter()
            .rev()
            .find(|w| w.key == "sucrose.a4" && w.covers(at))
        {
            let donor = self.panels_before_share(base, w.start, hp)?;
            let mastery = donor[w.role][ElementalMastery] * 0.2;
            for (i, member) in p.iter_mut().enumerate() {
                if i != w.role {
                    member.add("Sucrose", ElementalMasteryExtra, mastery);
                    member.finish()?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn wind_bonus(
        &self,
        p: &mut Panel,
        source: &[Panel; 4],
        role: usize,
        at: Position,
        state: Option<SpecialState>,
    ) {
        let party = &self.team.rotation.characters;
        if let Some(i) = self.role("Vesna").filter(|&i| i != role) {
            p.add(
                "Vesna",
                StellarSwirlBaseBonus,
                (source[i][ATK] * 0.00007).min(0.14),
            );
        }
        if let Some(i) = self.role("Vodyanitsa") {
            let c = &party[i];
            if c.constellation >= 6 && self.compiled.covered("vodySong", at) {
                p.add("Vodyanitsa", StellarSwirlElevation, 0.25);
            }
            if state.is_some_and(|s| s.wandering_active)
                && self.compiled.covered("vodyanitsa.c2", at)
                && (c.constellation >= 6 || self.compiled.active_at(at) == role)
            {
                p.add("Vodyanitsa", StellarSwirlCritDamage, 0.6);
            }
        }
    }
    fn faruzan(
        &self,
        p: &mut Panel,
        source: &[Panel; 4],
        e: &Event,
        target: usize,
        s: Option<&Segment>,
    ) {
        let Some(i) = self.role("Faruzan") else {
            return;
        };
        let c = &self.team.rotation.characters[i];
        if self
            .compiled
            .covered(&format!("faruzan.shred/{target}"), e.at)
        {
            p.add("Faruzan", ResMinusAnemo, 0.3);
        }
        if self.compiled.covered("faruzan.benefit", e.at) {
            let bonus = [
                0.18, 0.1935, 0.207, 0.225, 0.2385, 0.252, 0.27, 0.288, 0.306, 0.324, 0.342, 0.36,
                0.3825, 0.405, 0.4275,
            ][c.skill3];
            p.add("Faruzan", AnemoBonus, bonus);
            if c.constellation >= 6 {
                let star = s.is_none_or(|s| s.model.as_deref() == Some("direct.stellarSwirl"));
                p.add(
                    "Faruzan",
                    if star {
                        StellarSwirlCritDamage
                    } else {
                        CriticalDamageAnemo
                    },
                    0.4,
                );
            }
        }
        if s.is_some_and(|s| s.state["faruzanGuard"] == target) {
            p.add(
                "Faruzan",
                ExtraDmgBase,
                0.32 * self.equipment.support_base_attack(i, &source[i]),
            );
        }
    }
    fn tearsong(&self, p: &mut Panel, source: &[Panel; 4]) {
        let owner = self.role("Vodyanitsa").unwrap();
        p.add(
            "Vodyanitsa",
            StellarSwirlFlat,
            ((source[owner][HP] - 40000.) * 0.26).clamp(0., 6500.),
        );
    }

    pub(super) fn wind_hit(
        &self,
        p: &mut Panel,
        source: &[Panel; 4],
        s: &Segment,
        e: &Event,
        j: usize,
    ) {
        if s.element == Element::Anemo {
            self.faruzan(p, source, e, e.targets[j], Some(s));
        }
        if s.model.as_deref() == Some("direct.stellarSwirl")
            && s.state["vodyTargets"]
                .as_u64()
                .is_some_and(|n| n > j as u64)
        {
            self.tearsong(p, source);
        }
    }
    pub(super) fn wind_reaction(
        &self,
        p: &mut Panel,
        source: &[Panel; 4],
        role: usize,
        e: &Event,
        kind: ImpactKind,
        target: usize,
    ) {
        self.stellar_bonus(p, source, role, e.at, true, e.special_before);
        self.stellar_resistance(p, e.at, e.special_before);
        if let Some(uses) = self.compiled.tearsong.get(&e.id) {
            if e.targets[..uses[role]].contains(&target) {
                self.tearsong(p, source);
            }
        }
        if kind == ImpactKind::Wind {
            self.faruzan(p, source, e, target, None);
            if e.special_before
                .is_some_and(|state| state.wandering_anemo_shred)
            {
                p.add("Vodyanitsa", ResMinusAnemo, 0.35);
            }
        } else {
            if self.compiled.covered("escoffier.a4", e.at) {
                let n = self
                    .elements
                    .iter()
                    .filter(|&&x| matches!(x, Element::Cryo | Element::Hydro))
                    .count();
                p.add("Escoffier", ResMinusCryo, [0., 0.05, 0.1, 0.15, 0.55][n]);
            }
            if let Some(i) = self
                .role("Vodyanitsa")
                .filter(|_| self.compiled.covered("vodyanitsa.skill.resistance", e.at))
            {
                p.add("Vodyanitsa", ResMinusCryo, self.song_reduction(i));
            }
        }
    }
}
