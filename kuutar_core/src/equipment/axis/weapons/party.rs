use super::{
    manual, within, Compiled, Health, Kind::*, Panel, Position, Result, Rules, Team, Time,
};
use crate::{panel::Stat::*, team::DamageScope};

impl Rules {
    fn movement(&self, i: usize, at: Position, freedom: bool) -> bool {
        let role = &self.facts.roles[i];
        let mut n = 0;
        let mut ready = Time::default();
        let cap = if freedom { 2 } else { 4 };
        let mut trigger = |p: Position| {
            if p >= at || p.time < ready {
                return false;
            }
            n += 1;
            if n == cap {
                n = 0;
                ready = p.time + Time::ms(20000);
                within(p, at, 12000)
            } else {
                ready = p.time + Time::ms(if freedom { 500 } else { 300 });
                false
            }
        };
        if freedom {
            self.facts.own(i).any(|h| trigger(h.at))
        } else {
            role.hits
                .iter()
                .any(|h| h.on && matches!(h.kind, Normal | Charged) && trigger(h.at))
        }
    }

    pub(super) fn party(
        &self,
        team: &Team,
        compiled: &Compiled,
        p: &mut [Panel; 4],
        at: Position,
        hp: &Health,
    ) -> Result<()> {
        let active = compiled.active_at(at);
        let mut attack = 0f64;
        let mut freedom = 0f64;
        let mut oath = [0f64; 4];
        let mut wolf = 0f64;
        let mut echoes = [0f64; 4];
        let mut tales = [0f64; 4];
        let mut blade = 0f64;
        for (i, spec) in self.weapons.iter().enumerate() {
            let name = spec.name();
            let r = spec.rank();
            let k = (r + 3.) * 0.25;
            match name {
                "AThousandFloatingDreams" => {
                    for (j, stats) in p.iter_mut().enumerate() {
                        if j != i {
                            stats.add(name, ElementalMastery, 38. + 2. * r);
                        }
                    }
                }
                "ThrillingTalesOfDragonSlayers" => {
                    let mut ready = Time::default();
                    for s in self
                        .facts
                        .switches
                        .iter()
                        .filter(|s| s.from == i && s.at < at)
                    {
                        if s.at.time >= ready {
                            ready = s.at.time + Time::ms(20000);
                            if at.time < s.at.time + Time::ms(10000) {
                                tales[s.to] = tales[s.to].max(0.18 + 0.06 * r);
                            }
                        }
                    }
                }
                "SymphonistOfScents" => {
                    for (j, value) in echoes.iter_mut().enumerate() {
                        if hp.equipment[i].sweet_until[j] > at.time {
                            *value = value.max(0.24 + 0.08 * r);
                        }
                    }
                }
                "GoldenFrostboundOath"
                    if self.facts.favor(i, at)
                        && compiled.special_at(at).is_some_and(|s| s.moon_cages) =>
                {
                    for (j, value) in oath.iter_mut().enumerate() {
                        if i != j {
                            *value = value.max(0.15 + 0.05 * r);
                        }
                    }
                }
                "AthameArtis" if i != active && self.facts.roles[i].hit(Burst, at, 3000) => {
                    blade = blade.max(0.12 + 0.04 * r)
                }
                "FreedomSworn" | "SongOfBrokenPines" => {
                    let sword = name == "FreedomSworn";
                    if self.movement(i, at, sword) {
                        attack = attack.max(0.20 * k);
                        if sword {
                            freedom = freedom.max(0.16 * k);
                        }
                    }
                }
                "WavebreakersFin" | "MouunsMoon" | "Akuoumaru" => p[i].add(
                    name,
                    BonusElementalBurst,
                    0.4 * k * manual(team, i, "rate")?,
                ),
                "WolfsGravestone" => wolf = wolf.max(0.4 * k * manual(team, i, "rate")?),
                "Slingshot" => {
                    let bonus = (0.40 + 0.06 * r) * manual(team, i, "close_rate")? - 0.1;
                    p[i].add(name, BonusNormalAttack, bonus);
                    p[i].add(name, BonusChargedAttack, bonus);
                }
                "Deathmatch" => {
                    let value = k * manual(team, i, "ge2_rate")?;
                    p[i].add(name, ATKPercentage, -0.08 * value);
                    p[i].add(name, DEFPercentage, 0.16 * value);
                }
                "ToukabouShigure" => {
                    let targets = if team.damage_scope == DamageScope::All {
                        compiled.replay.targets.len() as f64
                    } else {
                        1.
                    };
                    p[i].add(
                        name,
                        BonusBase,
                        0.16 * k * manual(team, i, "rate")? / targets,
                    );
                }
                "DaybreakChronicles" => {
                    for (stat, n) in [BonusNormalAttack, BonusElementalSkill, BonusElementalBurst]
                        .into_iter()
                        .zip(self.facts.daybreak(i, at))
                    {
                        p[i].add(name, stat, 0.1 * k * n);
                    }
                }
                "TorrentsOfSpring" => {
                    let (live, strong) = self.facts.torrents(i, at);
                    if strong {
                        p[i].add(name, ATKPercentage, 0.16 * k);
                    }
                    if live {
                        p[active].add(
                            name,
                            EnhanceStellarSuperconduct,
                            crate::equipment::torrents_bonus(k, strong),
                        );
                    }
                }
                "FinaleOfTheDeep" | "FlowingPurity" => {
                    let state = &hp.equipment[i];
                    if at.time < state.clear_until {
                        if name == "FinaleOfTheDeep" {
                            p[i].add(name, ATKFixed, (state.cleared * 0.024).min(150.) * k);
                        } else {
                            let gain = (state.cleared * 0.00002).min(0.12) * k;
                            for stat in [
                                PyroBonus,
                                HydroBonus,
                                ElectroBonus,
                                CryoBonus,
                                GeoBonus,
                                AnemoBonus,
                                DendroBonus,
                            ] {
                                p[i].add(name, stat, gain);
                            }
                        }
                    }
                }
                _ => (),
            }
        }
        if blade > 0. {
            p[active].add("AthameArtis", ATKPercentage, blade);
        }
        for (i, v) in p.iter_mut().enumerate() {
            if echoes[i] > 0. {
                v.add("SymphonistOfScents", ATKPercentage, echoes[i]);
            }
            if tales[i] > 0. {
                v.add("ThrillingTalesOfDragonSlayers", ATKPercentage, tales[i]);
            }
            if oath[i] > 0. {
                v.add("GoldenFrostboundOath", GeoBonus, oath[i]);
                v.add("GoldenFrostboundOath", EnhanceMoonCrystallize, oath[i]);
            }
            if attack > 0. {
                v.add("Millennial Movement", ATKPercentage, attack);
            }
            if wolf > 0. {
                v.add("WolfsGravestone", ATKPercentage, wolf);
            }
            if freedom > 0. {
                for stat in [BonusNormalAttack, BonusChargedAttack, BonusPlungingAttack] {
                    v.add("FreedomSworn", stat, freedom);
                }
            }
        }
        Ok(())
    }

    pub(super) fn derived(
        &self,
        compiled: &Compiled,
        p: &mut [Panel; 4],
        at: Position,
        hp: &Health,
    ) -> Result<()> {
        let mut key = None;
        let mut peak = None;
        let mut refresh = false;
        for (i, spec) in self.weapons.iter().enumerate() {
            let name = spec.name();
            let rank = spec.rank();
            match name {
                "WanderingEvenstar" | "MakhairaAquamarine" | "XiphosMoonlight" => {
                    let (stat, scale) = if name == "XiphosMoonlight" {
                        (Recharge, 0.00027 + 0.00009 * rank)
                    } else {
                        (ATKFromSecondaryConversion, 0.18 + 0.06 * rank)
                    };
                    let grant = p[i][ReactionMastery] * scale;
                    for (j, target) in p.iter_mut().enumerate() {
                        target.add(name, stat, if i == j { grant } else { grant * 0.3 });
                    }
                    refresh = true;
                }
                "KeyOfKhajNisut" | "PeakPatrolSong" => {
                    let is_key = name == "KeyOfKhajNisut";
                    let state = hp.equipment[i];
                    if state.share_until > at.time {
                        let latest = if is_key { &mut key } else { &mut peak };
                        if latest.is_none_or(|(prev, _)| prev <= state.share_until) {
                            *latest = Some((state.share_until, state.share));
                        }
                    }
                }
                "HymnOfTheMaelstrom" => {
                    let layers =
                        hp.equipment[i].hymn(at) * if self.facts.boosted(at) { 1.75 } else { 1. };
                    let value = ((p[i][HP] - 40000.).max(0.) / 1000. * (0.03 + 0.01 * rank) / 10.)
                        .min(0.06 + 0.02 * rank)
                        * layers;
                    p[compiled.active_at(at)].add(name, ATKPercentage, value);
                    refresh = true;
                }
                _ => (),
            }
        }
        if let Some((_, value)) = key {
            for v in &mut *p {
                v.add("KeyOfKhajNisut", ElementalMasteryExtra, value);
            }
            refresh = true;
        }
        if let Some((_, value)) = peak {
            for v in &mut *p {
                for stat in [
                    PyroBonus,
                    HydroBonus,
                    ElectroBonus,
                    CryoBonus,
                    GeoBonus,
                    AnemoBonus,
                    DendroBonus,
                ] {
                    v.add("PeakPatrolSong", stat, value);
                }
            }
        }
        if refresh {
            for v in p {
                v.finish()?;
            }
        }
        Ok(())
    }
}
