use super::{Health, Plan};
use crate::{
    branches::{anastasya_mercy, danica_clean, danica_guard, traveler_glow},
    panel::{Panel, Stat::*},
    rotation::Segment,
    special::SpecialState,
    timeline::{Element, Position, Time},
};
use serde_json::{json, Value};

pub(super) fn neutral(name: &str) -> Value {
    match name {
        "Anastasya" => {
            json!({"Anastasya":{"protection":0,"radiance":0,"cryo_honors":0,"non_cryo_honors":0,"burst_active":false}})
        }
        "Danica" => {
            json!({"Danica":{"form":0,"radiance":false,"ode":0,"burst_active":false,"cleaning_stacks":0,"order":false}})
        }
        "Diona" => json!({"Diona":{"hp_below_50":false}}),
        "AetherCryo" | "LumineCryo" => {
            json!({(name):{"cold_glow_stacks":0,"radiance_mode":0,"c2_em_state":0}})
        }
        _ => unreachable!("glimmer role"),
    }
}

// Each share keeps the element of the character who received it on cast.
fn honor_shares(
    elements: &[Element; 4],
    role: usize,
    owner: usize,
    c1: bool,
    self_sealed: Option<bool>,
    all: bool,
) -> (f64, f64) {
    let own = if elements[role] == Element::Cryo {
        (1., 0.)
    } else {
        (0., 1.)
    };
    if all || (self_sealed == Some(false) && role == owner) {
        let cryo = elements.iter().filter(|&&e| e == Element::Cryo).count() as f64;
        return (cryo, 4. - cryo);
    }
    match self_sealed {
        None => own,
        // When Anastasya is sealed, each teammate inherits her Cryo share.
        Some(true) if role != owner => (own.0 + if c1 { 1. } else { 1. / 3. }, own.1),
        Some(_) if c1 => own,
        Some(_) => (0., 0.),
    }
}

impl Plan<'_> {
    fn honor(&self, role: usize, owner: usize, at: Position) -> (f64, f64) {
        let c = &self.team.rotation.characters[owner];
        if !c.talent1() || !self.compiled.covered("anastasya.honor", at) {
            return (0., 0.);
        }

        let seal = self
            .compiled
            .windows
            .iter()
            .rev()
            .find(|w| w.key.starts_with("anastasya.seal/") && w.covers(at));
        let all = owner == role
            && seal.is_some_and(|w| at.time + Time::ms(8000) >= w.end)
            && self
                .compiled
                .segments
                .iter()
                .any(|s| s.role == owner && s.index == 33 && s.at == at);
        honor_shares(
            &self.elements,
            role,
            owner,
            c.constellation >= 1,
            seal.map(|w| w.key == "anastasya.seal/1"),
            all,
        )
    }

    pub(super) fn glimmer_panels(&self, p: &mut [Panel; 4], at: Position, hp: Health) {
        let live = |k: &str| self.compiled.covered(k, at);
        let party = &self.team.rotation.characters;
        if let Some(i) = self.role("Anastasya") {
            for (role, member) in p.iter_mut().enumerate() {
                let (cryo, other) = self.honor(role, i, at);
                let scale = if party[i].constellation >= 4 { 1.3 } else { 1. };
                member.add("Anastasya", CriticalDamage, 0.12 * (cryo + other) * scale);
                if party[i].constellation >= 1 {
                    member.add("Anastasya", ATKPercentage, 0.15 * cryo * scale);
                    member.add("Anastasya", ElementalMastery, 60. * other * scale);
                }
            }
        }
        if let Some(i) = self.role("Danica") {
            if party[i].talent2() && live("danica.form/1") && live("danica.anchor") {
                p[i].add("Danica", ATKPercentage, 0.2);
            }
        }
        for (i, c) in party.iter().enumerate() {
            if matches!(c.name.as_str(), "AetherCryo" | "LumineCryo") && c.constellation >= 2 {
                for (r, member) in p.iter_mut().enumerate() {
                    let active = |key: &str| {
                        self.compiled
                            .windows
                            .iter()
                            .any(|w| w.role == i && w.key == key && w.covers(at))
                    };
                    if active(&format!("traveler.share/{r}")) {
                        let mastery = if active(&format!("traveler.upgrade/{r}")) {
                            120.
                        } else {
                            60.
                        };
                        member.add(&c.name, ElementalMastery, mastery);
                    }
                }
            }
        }
        if self
            .role("Diona")
            .is_some_and(|i| party[i].constellation >= 6)
        {
            for (r, member) in p.iter_mut().enumerate() {
                if live(&format!("diona.visit/{r}")) {
                    if hp.ratios[r] > 0.5 {
                        member.add("Diona", ElementalMastery, 200.);
                    } else {
                        member.add("Diona", IncomingHealingBonus, 0.3);
                    }
                }
            }
        }
    }

    pub(super) fn glimmer_bonus(
        &self,
        p: &mut Panel,
        source: &[Panel; 4],
        role: usize,
        at: Position,
        swirl: bool,
    ) {
        let party = &self.team.rotation.characters;
        let live = |key: &str| self.compiled.covered(key, at);
        let (base, bonus, elevation, crit) = if swirl {
            (
                StellarSwirlBaseBonus,
                StellarSwirlBonus,
                StellarSwirlElevation,
                StellarSwirlCritDamage,
            )
        } else {
            (
                StellarConductBaseBonus,
                EnhanceStellarSuperconduct,
                StellarConductElevation,
                StellarConductCritDamage,
            )
        };
        if let Some(i) = self.role("Anastasya") {
            let c = &party[i];
            if i != role {
                p.add("Anastasya", base, (source[i][ATK] * 0.00007).min(0.14));
            }
            if live("anastasya.mercy") {
                p.add("Anastasya", bonus, anastasya_mercy(c.skill3));
            }
            if c.constellation >= 2 {
                if role != i {
                    p.add("Anastasya", elevation, 0.05);
                }
                if live("anastasya.tap") {
                    p.add("Anastasya", crit, 0.5);
                }
                if live("anastasya.c6") {
                    let tap = self
                        .compiled
                        .windows
                        .iter()
                        .rev()
                        .find(|w| {
                            w.start <= at && matches!(&*w.key, "anastasya.tap" | "anastasya.hold")
                        })
                        .is_some_and(|w| w.key == "anastasya.tap");
                    if tap {
                        p.add("Anastasya", elevation, 0.1);
                    } else if i == role {
                        p.add("Anastasya", elevation, 0.2);
                    }
                }
            }
        }
        for (i, c) in party.iter().enumerate() {
            if matches!(c.name.as_str(), "AetherCryo" | "LumineCryo") {
                p.add(&c.name, base, (source[i][ATK] * 0.000035).min(0.07));
                if c.constellation >= 6 && role != i {
                    if let Some(n) =
                        self.compiled.windows.iter().find(|w| {
                            w.role == i && w.key.starts_with("traveler.c6/") && w.covers(at)
                        })
                    {
                        let count = n.key.split_once('/').unwrap().1.parse::<u8>().unwrap();
                        p.add(&c.name, bonus, 0.05 * f64::from(count));
                    }
                }
            }
        }
        if self
            .role("Diona")
            .is_some_and(|i| party[i].constellation >= 6)
        {
            let key = if swirl { "swirl" } else { "conduct" };
            if live(&format!("diona.{key}/{role}")) {
                p.add("Diona", bonus, 0.4);
            }
        }
        if swirl {
            return;
        }
        if let Some(i) = self.role("Danica") {
            let c = &party[i];
            let atk = source[i][ATK];
            if i != role {
                p.add("Danica", base, (atk * 0.00007).min(0.14));
            }
            if live("danica.anchor") && c.constellation >= 6 {
                p.add("Danica", elevation, 0.15);
                if live("danica.form/1") && self.compiled.active_at(at) == role {
                    p.add("Danica", bonus, (atk * 0.0001).min(0.4));
                }
            }
        }
    }

    pub(super) fn glimmer_resistance(
        &self,
        p: &mut Panel,
        at: Position,
        state: Option<SpecialState>,
    ) {
        if let Some(i) = self.role("Danica") {
            let c = &self.team.rotation.characters[i];
            if self.compiled.covered("danica.anchor", at) && c.talent1() {
                let polar = state.is_some_and(|s| s.radiance);
                p.add("Danica", ResMinusElectro, if polar { 0.3 } else { 0.15 });
                if polar {
                    p.add("Danica", ResMinusCryo, 0.3);
                }
            }
        }
    }

    pub(super) fn glimmer_hit(&self, p: &mut Panel, source: &[Panel; 4], s: &Segment) {
        let party = &self.team.rotation.characters;
        let live = |k| self.compiled.covered(k, s.at);
        let conduct = matches!(
            s.model.as_deref(),
            Some("direct.stellarConduct" | "reaction.stellarConduct")
        );
        let owner = &party[s.role];
        if matches!(owner.name.as_str(), "AetherCryo" | "LumineCryo") && s.index == 12 {
            p.add(
                &owner.name,
                BonusElementalBurst,
                traveler_glow(owner.skill3) * s.state["travelerGlow"].as_f64().unwrap(),
            );
        }
        if let Some(i) = self.role("Danica") {
            let c = &party[i];
            let mut atk = source[i][ATK];
            if live("danica.anchor") && live("danica.burst/1") {
                let convertible = (atk - source[i][ATKFromSecondaryConversion]).min(4000.);
                let rate = danica_guard(c.skill3) * if c.constellation >= 1 { 2. } else { 1. };
                let transfer = convertible * rate;
                p.add("Danica", ATKFromSecondaryConversion, transfer);
                if matches!(&*owner.name, "Anastasya" | "Danica") {
                    let term = |value: f64| (value * 0.00007).min(0.14);
                    let change = term(p[ATK] + transfer) - term(p[ATK]);
                    p.add(&owner.name, StellarConductBaseBonus, change);
                    if owner.name == "Anastasya" {
                        p.add("Anastasya", StellarSwirlBaseBonus, change);
                    }
                }
                if i == s.role {
                    atk += transfer;
                }
            }
            if conduct {
                let n = s.state["danicaOde"].as_u64().unwrap_or(0);
                if n > 0 && c.constellation >= 2 {
                    let factor = if i == s.role && live("danica.form/2") && n >= 2 {
                        5.
                    } else {
                        0.8
                    };
                    p.add("Danica", StellarConductFlat, atk * factor);
                }
                if i == s.role
                    && matches!(s.index, 11 | 23)
                    && live("danica.anchor")
                    && live("danica.burst/2")
                {
                    p.add(
                        "Danica",
                        EnhanceStellarSuperconduct,
                        danica_clean(c.skill3) * if c.constellation >= 1 { 2.2 } else { 1. },
                    );
                }
            }
        }
    }
}

#[test]
fn honor_sources_follow_the_original_holders() {
    use Element::{Cryo, Electro};
    let party = [Electro, Cryo, Cryo, Electro];
    assert_eq!(
        honor_shares(&party, 1, 1, true, Some(false), false),
        (2., 2.)
    );
    assert_eq!(
        honor_shares(&party, 0, 1, true, Some(false), false),
        (0., 1.)
    );
    assert_eq!(
        honor_shares(&party, 0, 1, true, Some(true), false),
        (1., 1.)
    );
    assert_eq!(
        honor_shares(&party, 2, 1, true, Some(true), false),
        (2., 0.)
    );
    assert_eq!(
        honor_shares(&party, 0, 1, false, Some(true), false),
        (1. / 3., 1.)
    );
    assert_eq!(
        honor_shares(&party, 1, 1, false, Some(true), false),
        (0., 0.)
    );
    assert_eq!(honor_shares(&party, 1, 1, true, Some(true), true), (2., 2.));
    assert_eq!(honor_shares(&party, 0, 1, true, None, false), (0., 1.));
}
