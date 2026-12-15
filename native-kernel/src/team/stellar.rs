use super::Plan;
use crate::{
    panel::{Panel, Stat::*},
    rotation::Segment,
    special::{CoreMode, SpecialState},
    timeline::{Element, Event, Position},
    Result,
};

pub(super) fn yae_bonus(s: &Segment) -> Option<f64> {
    (s.state["yaeEnhanced"] == true).then_some(0.8)
}

const PRECISION: [f64; 15] = [
    0.1166, 0.1272, 0.1378, 0.1484, 0.159, 0.1696, 0.1802, 0.1908, 0.2014, 0.212, 0.2247, 0.2374,
    0.2502, 0.2629, 0.2756,
];
const DIRECTIVE: [f64; 15] = [
    0.2432, 0.26144, 0.27968, 0.304, 0.32224, 0.34048, 0.3648, 0.38912, 0.41344, 0.43776, 0.46208,
    0.4864, 0.5168, 0.5472, 0.5776,
];

impl Plan<'_> {
    pub(super) fn resource(&self, name: &str, at: Position) -> f64 {
        self.compiled
            .resources
            .iter()
            .rev()
            .find(|r| r.at <= at && r.resource == name && r.enabled)
            .map_or(0., |r| r.after)
    }

    fn splendor(&self, role: usize, owner: usize, at: Position) -> f64 {
        let c = &self.team.rotation.characters[owner];
        if !c.talent1() || !self.compiled.covered("odette.double", at) {
            return 0.;
        }
        let shared = self.resource("odette.splendor", at);
        if role != owner {
            return shared;
        }
        let total = if c.constellation >= 1 { 6. } else { 4. };
        if c.constellation >= 6 {
            total
        } else {
            total - shared
        }
    }
    fn precision(&self, at: Position) -> f64 {
        if self.compiled.covered("alyosha.precision", at) {
            self.resource("alyosha.precision", at)
        } else {
            0.
        }
    }

    pub(super) fn stellar_panels(&self, p: &mut [Panel; 4], at: Position) {
        let state = self.compiled.special_at(at);
        let live = |key| self.compiled.covered(key, at);
        let party = &self.team.rotation.characters;
        let active = self.compiled.active_at(at);
        if let Some(s) = state.filter(|s| s.radiance) {
            for member in p.iter_mut() {
                member.add("radiance", CryoBonus, s.element_bonus);
                member.add("radiance", ElectroBonus, s.element_bonus);
            }
            if let Some(i) = self.role("Qiqi").filter(|&i| party[i].constellation >= 2) {
                p[i].add("Qiqi", ATKPercentage, 0.5);
            }
        }
        if let Some(i) = self.role("Odette").filter(|&i| party[i].constellation >= 2) {
            for (r, member) in p.iter_mut().enumerate() {
                member.add("Odette", ATKPercentage, 0.07 * self.splendor(r, i, at));
            }
        }
        if let Some(i) = self.role("Alyosha") {
            let n = self.precision(at);
            p[active].add("Alyosha", ATKPercentage, PRECISION[party[i].skill2] * n);
            if party[i].constellation >= 6 && n == 2. {
                p[active].add("Alyosha", ElementalMastery, 100.);
            }
        }
        if let Some(i) = self.role("YaeMiko") {
            let co = party[i].constellation;
            let count = self
                .compiled
                .windows
                .iter()
                .filter(|w| w.key == "yae.sakura" && w.covers(at))
                .count();
            let rank = count + usize::from(count > 0 && co >= 2);
            for (r, member) in p.iter_mut().enumerate() {
                if co >= 2 && (i == r || active == r) {
                    member.add(
                        "YaeMiko",
                        ElementalMastery,
                        [0., 60., 90., 120., 200.][rank],
                    );
                }
                if live("yae.c1") {
                    member.add("YaeMiko", ElectroBonus, 0.5);
                }
                if live("yae.c4") {
                    member.add("YaeMiko", ElectroBonus, 0.2);
                }
            }
            if co >= 4 {
                p[i].add("YaeMiko", BonusElementalBurst, 1.);
            }
        }
        if let Some(i) = self.role("Mitya") {
            if let Some(core) = state.and_then(|s| s.mitya) {
                let c = &party[i];
                let live = core.mode.is_some();
                let steady = core.mode == Some(CoreMode::Steady);
                for (r, member) in p.iter_mut().enumerate() {
                    if steady && c.talent1() {
                        member.add("Mitya", ElementalMastery, 30. * f64::from(core.beacons));
                    }
                    if c.constellation >= 2 && live {
                        if steady {
                            member.add("Mitya", ElementalMastery, 123.);
                        } else if r == active {
                            member.add("Mitya", ElementalMastery, 234.);
                        }
                    }
                    if c.constellation >= 1 && r == active && live {
                        member.add("Mitya", CriticalDamage, 0.4);
                    }
                }
                p[i].add("Mitya", CriticalRate, 0.05 * f64::from(core.crit_stacks));
            }
        }
        if live("valeriy.c2") {
            for member in p.iter_mut() {
                member.add("Valeriy", ElementalMastery, 100.);
            }
        }
    }

    // Static equipment panels already contain the self conversion. Only the
    // change from event-driven attack and mastery enters a second time.
    pub(super) fn stellar_conversion(&self, base: &[Panel; 4], p: &mut [Panel; 4]) -> Result<()> {
        for (i, c) in self.team.rotation.characters.iter().enumerate() {
            match c.name.as_str() {
                "Sandrone" | "AetherCryo" | "LumineCryo" if c.talent2() => {
                    let term =
                        |a: &Panel| ((a[ATK] - a[ATKFromSecondaryConversion]) * 0.08).min(160.);
                    p[i].add(&c.name, ElementalMasteryExtra, term(&p[i]) - term(&base[i]));
                    p[i].finish()?;
                }
                "Vesna" => {
                    let term = |a: &Panel| (a[ATK] * 0.00007).min(0.14);
                    p[i].add("Vesna", StellarSwirlBaseBonus, term(&p[i]) - term(&base[i]));
                }
                "Anastasya" | "Danica" => {
                    let term = |a: &Panel| (a[ATK] * 0.00007).min(0.14);
                    p[i].add(
                        &c.name,
                        StellarConductBaseBonus,
                        term(&p[i]) - term(&base[i]),
                    );
                    if c.name == "Anastasya" {
                        p[i].add(&c.name, StellarSwirlBaseBonus, term(&p[i]) - term(&base[i]));
                    }
                }
                "YaeMiko" if c.talent2() => p[i].add(
                    "YaeMiko",
                    BonusElementalSkill,
                    (p[i][ReactionMastery] - base[i][ReactionMastery]) * 0.0015,
                ),
                "Mitya" => {
                    let term = |a: &Panel| (a[ReactionMastery] * 0.00028).min(0.14);
                    p[i].add(
                        "Mitya",
                        StellarConductBaseBonus,
                        term(&p[i]) - term(&base[i]),
                    );
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(super) fn stellar_bonus(
        &self,
        p: &mut Panel,
        source: &[Panel; 4],
        role: usize,
        at: Position,
        swirl: bool,
        state: Option<SpecialState>,
    ) {
        self.glimmer_bonus(p, source, role, at, swirl);
        let party = &self.team.rotation.characters;
        let live = |key| self.compiled.covered(key, at);
        let (base, bonus, elevation) = if swirl {
            (
                StellarSwirlBaseBonus,
                StellarSwirlBonus,
                StellarSwirlElevation,
            )
        } else {
            (
                StellarConductBaseBonus,
                EnhanceStellarSuperconduct,
                StellarConductElevation,
            )
        };
        if let Some(i) = self.role("Sandrone") {
            let c = &party[i];
            p.add("Sandrone", base, (source[i][ATK] * 0.00007).min(0.14));
            if c.constellation >= 1 && live("sandrone.decoding") {
                p.add("Sandrone", bonus, 0.3);
            }
            if c.constellation >= 6 && i == role {
                p.add("Sandrone", elevation, 0.2);
            }
        }
        if let Some(i) = self.role("Odette") {
            let c = &party[i];
            p.add("Odette", base, (source[i][ATK] * 0.00007).min(0.14));
            let n = self.splendor(role, i, at);
            p.add("Odette", bonus, 0.15 * n);
            if c.constellation >= 6 && n > 0. {
                p.add("Odette", elevation, if i == role { 0.45 } else { 0.25 });
            }
            if live("odette.dream") {
                let dream = 0.14 + 0.04 * c.skill3 as f64;
                if role == i {
                    p.add("Odette", bonus, dream);
                } else if c.constellation >= 4 {
                    p.add("Odette", bonus, dream * 0.5);
                }
            }
        }
        if swirl {
            self.wind_bonus(p, source, role, at, state);
            return;
        }
        if let Some(i) = self.role("Qiqi") {
            if party[i].talent1() && live("qiqi.herald") && state.is_some_and(|s| s.radiance) {
                p.add("Qiqi", bonus, 0.5);
            }
        }
        if self.role("Alyosha").is_some()
            && role == self.compiled.active_at(at)
            && state.is_some_and(|s| s.radiance)
        {
            p.add("Alyosha", bonus, 0.2 * self.precision(at));
        }
        if let Some(i) = self.role("YaeMiko") {
            if live("yae.c1") {
                p.add("YaeMiko", bonus, 0.5);
            }
            if i == role && party[i].constellation >= 6 {
                p.add("YaeMiko", StellarConductCritDamage, 2.);
            }
        }
        if let Some(i) = self.role("Mitya").filter(|&i| i != role) {
            p.add(
                "Mitya",
                base,
                (source[i][ReactionMastery] * 0.00028).min(0.14),
            );
            if party[i].constellation >= 6 {
                p.add("Mitya", elevation, 0.2);
            }
        }
    }

    pub(super) fn stellar_resistance(
        &self,
        p: &mut Panel,
        at: Position,
        state: Option<SpecialState>,
    ) {
        self.glimmer_resistance(p, at, state);
        let Some(s) = state else {
            return;
        };
        let party = &self.team.rotation.characters;
        if let Some(i) = self.role("Odette") {
            if party[i].constellation >= 2
                && self.compiled.covered("odette.double", at)
                && (s.radiance || s.swirl_radiance)
            {
                p.add("Odette", ResMinusCryo, 0.2);
                p.add(
                    "Odette",
                    if s.radiance {
                        ResMinusElectro
                    } else {
                        ResMinusAnemo
                    },
                    0.2,
                );
            }
        }
        if let Some(i) = self.role("Mitya") {
            if party[i].constellation >= 2
                && s.field_active
                && s.mitya.is_some_and(|m| m.mode.is_some())
            {
                p.add("Mitya", ResMinusCryo, 0.2);
                p.add("Mitya", ResMinusElectro, 0.2);
            }
        }
    }

    pub(super) fn stellar_hit(
        &self,
        p: &mut Panel,
        source: &[Panel; 4],
        s: &Segment,
        e: &Event,
        j: usize,
    ) {
        let party = &self.team.rotation.characters;
        let conduct = matches!(
            s.model.as_deref(),
            Some("reaction.stellarConduct" | "direct.stellarConduct")
        );
        let swirl = s.model.as_deref() == Some("direct.stellarSwirl");
        if conduct || swirl {
            self.stellar_bonus(p, source, s.role, s.at, swirl, e.special_before);
        }
        self.stellar_resistance(p, s.at, e.special_before);
        if let Some(i) = self.role("Qiqi") {
            if s.state["qiqiC6"] == true {
                p.add("Qiqi", StellarConductFlat, 6. * source[i][ATK]);
            }
            if s.role == i
                && party[i].constellation >= 2
                && matches!(s.category.as_str(), "normal" | "charged")
                && e.before[j].aura.cryo_affected()
            {
                p.add("Qiqi", BonusBase, 0.15);
            }
        }
        if let Some(extra) = yae_bonus(s) {
            p.add("YaeMiko", ExtraDmgBase, extra * source[s.role][ATK]);
        }
        if let Some(i) = self.role("Valeriy") {
            let c = &party[i];
            if s.element == Element::Electro && self.compiled.covered("valeriy.c6", s.at) {
                p.add("Valeriy", CriticalElectro, 0.1);
                p.add("Valeriy", StellarConductCritDamage, 0.4);
            }
            if s.state["valeriyUsed"]
                .as_u64()
                .is_some_and(|n| n > j as u64)
            {
                let momentum = if c.talent2() {
                    0.003 * s.state["valeriyMomentum"].as_f64().unwrap()
                } else {
                    0.
                };
                let flat = (DIRECTIVE[c.skill1] + momentum) * source[i][ATK];
                if conduct {
                    p.add("Valeriy", StellarConductFlat, 3. * flat);
                } else {
                    p.add("Valeriy", ExtraDmgElectro, flat);
                }
            }
        }
    }
}
