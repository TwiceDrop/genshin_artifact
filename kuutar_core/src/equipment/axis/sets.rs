use super::{facts::*, Rules};
use crate::{
    panel::{elements, Panel, Stat::*},
    rotation::Compiled,
    team::Health,
    timeline::{Element, HitStatus, ManualReaction, Position, Time},
};

impl Facts {
    /// The on-field clock loses one star at each complete three-second
    /// interval. Time spent off field leaves the number of stars unchanged.
    fn stars(&self, role: usize, at: Position) -> bool {
        let mut n = 0u64;
        let mut front = self.first;
        let mut entry = Time::default();
        let mut tick = 0;
        let mut switches = self.switches.iter().filter(|s| s.at < at).peekable();
        let mut commands = self.roles[role]
            .commands
            .iter()
            .filter(|(p, k)| *p < at && matches!(k, Kind::Normal | Kind::Skill | Kind::Burst))
            .peekable();
        loop {
            let switch = switches.peek().map(|s| s.at);
            let cast = commands.peek().map(|c| c.0);
            let next = switch.unwrap_or(at).min(cast.unwrap_or(at));
            if front == role {
                let count = (next.time - entry).ticks() / Time::ms(3000).ticks();
                n = n.saturating_sub(count - tick);
                tick = count;
            }
            if switch == Some(next) {
                front = switches.next().unwrap().to;
                entry = next.time;
                tick = 0;
            } else if cast == Some(next) {
                commands.next();
                n = (n + 1).min(2);
            } else {
                return n != 0;
            }
        }
    }

    fn husk(&self, role: usize, at: Position) -> f64 {
        let mut n = 0u64;
        let mut on = self.first == role;
        let mut last = Time::default();
        let mut back = Time::default();
        let mut switches = self
            .switches
            .iter()
            .filter(|s| (s.from == role || s.to == role) && s.at < at)
            .peekable();
        let mut hits = spaced(
            self.roles[role]
                .hits
                .iter()
                .filter(|h| h.on && h.element == Element::Geo && h.at < at)
                .map(|h| h.at),
            300,
        )
        .peekable();
        loop {
            let switch = switches.peek().map(|s| s.at);
            let hit = hits.peek().copied();
            let next = switch.unwrap_or(at).min(hit.unwrap_or(at));
            if on {
                let lost = (next.time - last).ticks() / Time::ms(6000).ticks();
                n = n.saturating_sub(lost);
                last = last + Time::ms(6000 * lost);
            } else {
                let gained = (next.time - back).ticks() / Time::ms(3000).ticks();
                if gained != 0 {
                    n = (n + gained).min(4);
                    back = back + Time::ms(3000 * gained);
                    last = back;
                }
            }
            if switch == Some(next) {
                on = switches.next().unwrap().to == role;
                if !on {
                    back = next.time;
                }
            } else if hit == Some(next) {
                hits.next();
                n = (n + 1).min(4);
                last = next.time;
            } else {
                return n as f64;
            }
        }
    }
}

impl Rules {
    pub(super) fn set_panels(
        &self,
        compiled: &Compiled,
        p: &mut [Panel; 4],
        at: Position,
        hp: Health,
    ) {
        let active = compiled.active_at(at);
        let elapsed = at.time - self.facts.entered(at);
        let moon = self.moon as f64;
        let mut tenacity = false;
        let mut noblesse = false;
        let mut instructor = false;
        let mut maiden = false;
        let mut cinder = [false; 7];
        let mut crystal = None;
        let mut faith = false;
        let mut resolve = false;
        let mut furnace = false;
        for (i, panel) in p.iter_mut().enumerate() {
            if panel.sets.pair("TravelingDoctor") {
                panel.add("TravelingDoctor", IncomingHealingBonus, 0.2);
            }
            let name = panel.sets.full();
            if name.is_empty() {
                continue;
            }
            let on = i == active;
            let role = &self.facts.roles[i];
            let skill = |ms| role.cast(Kind::Skill, at, ms).is_some();
            let burst = |ms| role.cast(Kind::Burst, at, ms).is_some();
            let mut add = |stat, value| panel.add(name, stat, value);
            match name {
                "Berserker" if hp.ratios[i] < 0.7 => add(CriticalRate, 0.24),
                "MaidenBeloved" => maiden |= skill(10000) || burst(10000),
                "TenacityOfTheMillelith" => {
                    tenacity |= spaced(role.hits(Kind::Skill), 500).any(|t| within(t, at, 3000))
                }
                "NoblesseOblige" => noblesse |= burst(12000),
                "Instructor" => {
                    instructor |= self
                        .facts
                        .own(i)
                        .any(|h| h.active == i && within(h.at, at, 8000))
                }
                "MarechausseeHunter" => add(CriticalRate, 0.12 * hp.equipment[i].hunter.value(at)),
                "FragmentOfHarmonicWhimsy" => {
                    add(BonusBase, 0.18 * hp.equipment[i].changes.value(at))
                }
                "VermillionHereafter" => {
                    if let Some(start) = role
                        .cast(Kind::Burst, at, 16000)
                        .filter(|p| on && p.time >= self.facts.entered(at))
                    {
                        let n = hp.equipment[i].decreases;
                        add(
                            ATKPercentage,
                            0.08 + if n.start == Some(start) {
                                0.1 * n.count as f64
                            } else {
                                0.
                            },
                        );
                    }
                }
                "LongNightsOath" => {
                    let mut n = 0;
                    for kind in [Kind::Plunge, Kind::Charged, Kind::Skill] {
                        n += spaced(role.hits(kind), 1000)
                            .filter(|&t| within(t, at, 6000))
                            .count()
                            * if kind == Kind::Plunge { 1 } else { 2 };
                    }
                    add(BonusPlungingAttack, 0.15 * n.min(5) as f64);
                }
                "GoldenTroupe" if !on || elapsed < Time::ms(2000) => add(BonusElementalSkill, 0.25),
                "HeartOfDepth" | "MartialArtist" | "RetracingBolide" => {
                    let rate = match name {
                        "HeartOfDepth" if skill(15000) => 0.30,
                        "MartialArtist" if skill(8000) => 0.25,
                        "RetracingBolide" if self.facts.shield(compiled, at) => 0.40,
                        _ => 0.,
                    };
                    add(BonusNormalAttack, rate);
                    add(BonusChargedAttack, rate);
                }
                "NymphsDream" => {
                    let n = [
                        Kind::Normal,
                        Kind::Charged,
                        Kind::Plunge,
                        Kind::Skill,
                        Kind::Burst,
                    ]
                    .iter()
                    .filter(|&&k| role.hit(k, at, 8000))
                    .count()
                    .min(3);
                    add(ATKPercentage, [0., 0.07, 0.16, 0.25][n]);
                    add(HydroBonus, [0., 0.04, 0.09, 0.15][n]);
                }
                "ShimenawasReminiscence" | "DesertPavilionChronicle" => {
                    let value = if name == "ShimenawasReminiscence" {
                        0.50
                    } else if role.hit(Kind::Charged, at, 15000) {
                        0.40
                    } else {
                        0.
                    };
                    for k in [BonusNormalAttack, BonusChargedAttack, BonusPlungingAttack] {
                        add(k, value);
                    }
                }
                "UnfinishedReverie" => {
                    let burning = self.elements.contains(&Element::Dendro)
                        && self.elements.contains(&Element::Pyro);
                    let value = if burning {
                        5.
                    } else {
                        (10. - at.time.seconds().floor()).clamp(0., 5.)
                    };
                    add(BonusBase, 0.1 * value);
                }
                "FinaleOfTheDeepGalleries" if role.energy(at) == 0. => {
                    if !role.hit(Kind::Burst, at, 6000) {
                        add(BonusNormalAttack, 0.60);
                    }
                    if !role.hit(Kind::Normal, at, 6000) {
                        add(BonusElementalBurst, 0.60);
                    }
                }
                "CrimsonWitchOfFlames" => add(
                    PyroBonus,
                    0.075 * stacks(role.casts(Kind::Skill), at, 10000, 3, 0) as f64,
                ),
                "PaleFlame" => {
                    let n = stacks(role.hits(Kind::Skill), at, 7000, 2, 300);
                    add(ATKPercentage, 0.09 * n as f64);
                    if n == 2 {
                        add(PhysicalBonus, 0.25);
                    }
                }
                "HuskOfOpulentDreams" => {
                    let value = 0.06 * self.facts.husk(i, at);
                    add(GeoBonus, value);
                    add(DEFPercentage, value);
                }
                "NighttimeWhispersInTheEchoingWoods" if skill(10000) => add(GeoBonus, 0.20),
                "GildedDreams"
                    if spaced(self.facts.own(i).map(|h| h.at), 8000)
                        .any(|t| within(t, at, 8000)) =>
                {
                    let same = self
                        .elements
                        .iter()
                        .filter(|&&e| e == self.elements[i])
                        .count() as f64
                        - 1.;
                    add(ATKPercentage, 0.14 * same);
                    add(ElementalMastery, 50. * (3. - same));
                }
                "SpinMoonSerenade" if self.moon != 0 => {
                    faith |= role
                        .hits
                        .iter()
                        .any(|h| h.element != Element::Physical && within(h.at, at, 8000))
                        || role.lunar.iter().any(|&t| within(t, at, 8000));
                }
                "RealmMirrorNight" if self.moon != 0 => {
                    if self.facts.reactions.iter().any(|h| {
                        h.active == i && h.kind == Reaction::Lunar && within(h.at, at, 4000)
                    }) {
                        resolve = true;
                        add(CriticalRate, 0.15 * moon);
                    }
                }
                "AubadeOfMorningstarAndMoon"
                    if self.moon != 0 && (!on || elapsed < Time::ms(3000)) =>
                {
                    add(EnhanceMoonReaction, if self.moon == 2 { 0.6 } else { 0.2 });
                }
                "ADayCarvedFromRisingWinds" => {
                    if role.hits.iter().any(|h| {
                        matches!(
                            h.kind,
                            Kind::Normal | Kind::Charged | Kind::Skill | Kind::Burst
                        ) && within(h.at, at, 6000)
                    }) {
                        add(ATKPercentage, 0.25);
                    }
                }
                "ArchaicPetra" => {
                    for t in self
                        .facts
                        .reactions
                        .iter()
                        .filter(|h| h.active == i && within(h.at, at, 10000))
                    {
                        if let Reaction::Manual(ManualReaction::Crystallize(el)) = t.kind {
                            if crystal.is_none_or(|(p, _)| p <= t.at) {
                                crystal = Some((t.at, el));
                            }
                        }
                    }
                }
                "ScrollOfTheHeroOfCinderCity" => {
                    for h in self.facts.own(i).filter(|h| within(h.at, at, 15000)) {
                        let pair = h.kind.elements();
                        if pair.contains(&self.elements[i]) {
                            for element in pair {
                                cinder[element as usize] = true;
                            }
                        }
                    }
                }
                "ScarletProof" if self.facts.stellar(i, at, 10000, true) => {
                    add(CriticalRate, 0.16);
                    add(StellarSwirlBonus, 0.40);
                }
                "HeartOfTheFurnace" if self.facts.stellar(i, at, 12000, false) => {
                    furnace = true;
                    add(ATKPercentage, 0.12);
                }
                _ => (),
            }
        }
        for panel in p {
            if tenacity {
                panel.add("TenacityOfTheMillelith", ATKPercentage, 0.20);
                panel.add("TenacityOfTheMillelith", ShieldStrength, 0.30);
            }
            if maiden {
                panel.add("MaidenBeloved", IncomingHealingBonus, 0.20);
            }
            if noblesse {
                panel.add("NoblesseOblige", ATKPercentage, 0.20);
            }
            if instructor {
                panel.add("Instructor", ElementalMastery, 120.);
            }
            if faith {
                panel.moon_claim("SpinMoonSerenade", 0.10, 60. * moon);
            }
            if resolve {
                panel.moon_claim("RealmMirrorNight", 0.10, 0.);
            }
            if furnace {
                panel.add("HeartOfTheFurnace", EnhanceStellarSuperconduct, 0.50);
                panel.add("HeartOfTheFurnace", StellarSwirlBonus, 0.50);
            }
            if let Some((_, element)) = crystal {
                panel.add("ArchaicPetra", elements(element).0, 0.35);
            }
            for el in [
                Element::Hydro,
                Element::Cryo,
                Element::Electro,
                Element::Geo,
                Element::Anemo,
                Element::Pyro,
                Element::Dendro,
            ] {
                if cinder[el as usize] {
                    panel.add("ScrollOfTheHeroOfCinderCity", elements(el).0, 0.12);
                }
            }
        }
    }

    pub(crate) fn target(
        &self,
        party: &[Panel; 4],
        p: &mut Panel,
        role: usize,
        at: Position,
        status: &HitStatus,
        element: Element,
        model: Option<&str>,
    ) {
        self.aura(role, p, status);
        let name = p.sets.full();
        match name {
            "BlizzardStrayer" => p.add(name, CriticalAttacking, status.aura.blizzard_crit()),
            "Thundersoother" if status.aura.electro.amount > 0. => p.add(name, BonusBase, 0.35),
            "DisenchantmentInDeepShadow" if status.physical_res_minus > 0. => {
                p.add(name, CriticalRate, 0.16)
            }
            "EpochalAdvent" if element == Element::Cryo && self.facts.stars(role, at) => {
                let (key, value) = match model {
                    Some("reaction.stellarConduct" | "direct.stellarConduct") => {
                        (StellarConductCritRate, 0.4)
                    }
                    Some("reaction.stellarSwirl" | "direct.stellarSwirl") => {
                        (StellarSwirlCritRate, 0.4)
                    }
                    _ => (CriticalRate, 0.2),
                };
                p.add(name, key, value);
            }
            _ => (),
        }
        if party.iter().any(|s| s.sets.full() == "ViridescentVenerer") {
            for e in [Element::Cryo, Element::Hydro, Element::Electro] {
                if self.facts.reactions.iter().rev().any(|h| {
                    h.active == h.actor
                        && party[h.actor].sets.full() == "ViridescentVenerer"
                        && matches!(
                            h.kind,
                            Reaction::Wind | Reaction::Manual(ManualReaction::Swirl(_))
                        )
                        && h.kind.elements().contains(&e)
                        && h.targets.contains(&status.target)
                        && within(h.at, at, 10000)
                }) {
                    p.add("ViridescentVenerer", elements(e).1, 0.4);
                }
            }
        }
    }
}
