//! Physical follow-ups use the triggering build. Eligibility and attack
//! snapshots are resolved on the same timeline as the original contacts.
use super::{
    facts::{Facts, Kind, Role},
    Rules,
};
use crate::{
    hit::Breakdown,
    panel::{Panel, Stat::*},
    rotation::Compiled,
    team::Team,
    timeline::{Element, EndHit, EventKind, HitStatus, Position, Time},
};

#[derive(Clone, Copy)]
pub(crate) struct Pulse {
    pub role: usize,
    pub name: &'static str,
    pub label: &'static str,
    pub at: Position,
    pub snapshot: Option<Position>,
    pub target: Option<usize>,
    pub probability: f64,
    pub origin: usize,
    ratio: f64,
    cryo: Option<f64>,
    hp: bool,
    fixed: Option<f64>,
}

#[derive(Clone, Copy)]
enum Attack {
    Basic,
    BasicOrPlunge,
    Normal,
    Burst,
    Any,
}
impl Attack {
    fn accepts(self, k: Kind) -> bool {
        match self {
            Self::Basic => matches!(k, Kind::Normal | Kind::Charged),
            Self::BasicOrPlunge => matches!(k, Kind::Normal | Kind::Charged | Kind::Plunge),
            Self::Normal => k == Kind::Normal,
            Self::Burst => k == Kind::Burst,
            Self::Any => true,
        }
    }
}

struct Recipe {
    name: &'static str,
    label: &'static str,
    attack: Attack,
    chance: f64,
    cooldown: Time,
    ratio: f64,
}

impl Recipe {
    fn new(team: &Team, i: usize) -> Option<Self> {
        use Attack::*;
        let profile = &team.profiles[i];
        let n = profile.weapon.name.as_str();
        let r = profile.weapon.refine as f64;
        let rank = profile.weapon.refine as u64;
        // Messenger needs an explicit weak-point hit. Current action
        // packages expose no weak-point command.
        let (name, label, attack, chance, gap, ratio) = match n {
            "PrototypeArchaic" => (
                "PrototypeArchaic",
                "试作古华·粉碎",
                Basic,
                0.5,
                15000,
                1.8 + 0.6 * r,
            ),
            "SnowTombedStarsilver" => (
                "SnowTombedStarsilver",
                "雪葬的星银·恒霜",
                Basic,
                0.5 + 0.1 * r,
                10000,
                0.65 + 0.15 * r,
            ),
            "DebateClub" => (
                "DebateClub",
                "以理服人·有话直说",
                Basic,
                1.,
                3000,
                0.45 + 0.15 * r,
            ),
            "LuxuriousSeaLord" => (
                "LuxuriousSeaLord",
                "衔珠海皇·胜利！大鱼！",
                Burst,
                1.,
                15000,
                0.75 + 0.25 * r,
            ),
            "SkywardPride" => (
                "SkywardPride",
                "天空之傲·真空刃",
                Basic,
                1.,
                0,
                0.6 + 0.2 * r,
            ),
            "SkywardSpine" => (
                "SkywardSpine",
                "天空之脊·真空刃",
                Basic,
                0.5,
                2000,
                0.25 + 0.15 * r,
            ),
            "Frostbearer" => (
                "Frostbearer",
                "忍冬之果·恒冰晶核",
                Basic,
                0.5 + 0.1 * r,
                10000,
                0.65 + 0.15 * r,
            ),
            "DragonspineSpear" => (
                "DragonspineSpear",
                "龙脊长枪·恒冰晶核",
                Basic,
                0.5 + 0.1 * r,
                10000,
                0.65 + 0.15 * r,
            ),
            "Halberd" => ("Halberd", "钺矛·追加攻击", Normal, 1., 10000, 1.2 + 0.4 * r),
            "PrizedIsshinBlade" => (
                "PrizedIsshinBlade",
                "「一心传」名刀·祟灵",
                BasicOrPlunge,
                1.,
                8000,
                1.8,
            ),
            "SwordOfNarzissenkreuz"
                if team.narzissenkreuz_enabled
                    && !matches!(profile.character.name.as_str(), "Furina" | "Escoffier") =>
            {
                (
                    "SwordOfNarzissenkreuz",
                    "水仙十字之剑·荒芒冲击",
                    BasicOrPlunge,
                    1.,
                    12000,
                    1.2 + 0.4 * r,
                )
            }
            "SkywardAtlas" => (
                "SkywardAtlas",
                "天空之卷·浮游攻击",
                Normal,
                0.5,
                30000,
                1.2 + 0.4 * r,
            ),
            "EyeOfPerception" => (
                "EyeOfPerception",
                "昭心·昭心法球",
                Basic,
                0.5,
                (13 - rank) * 1000,
                2.1 + 0.3 * r,
            ),
            "FilletBlade" => (
                "FilletBlade",
                "吃虎鱼刀·决",
                Any,
                0.5,
                (16 - rank) * 1000,
                2. + 0.4 * r,
            ),
            "SwordOfDescension" => ("SwordOfDescension", "降临之剑·降世", Basic, 0.5, 10000, 2.),
            "SkywardBlade" => (
                "SkywardBlade",
                "天空之刃·破空之势",
                Basic,
                1.,
                0,
                0.15 + 0.05 * r,
            ),
            "CursedBlade" => (
                "CursedBlade",
                "笼钓瓶一心·切落风",
                BasicOrPlunge,
                1.,
                8000,
                1.8,
            ),
            "AshGravenDrinkingHorn" => (
                "AshGravenDrinkingHorn",
                "苍纹角杯·范围伤害",
                Any,
                1.,
                15000,
                0.3 + 0.1 * r,
            ),
            "TheFlute" => ("TheFlute", "笛剑·和音", Basic, 1., 500, 0.75 + 0.25 * r),
            _ => return None,
        };
        Some(Self {
            name,
            label,
            attack,
            chance,
            cooldown: Time::ms(gap),
            ratio,
        })
    }

    fn collect(
        &self,
        i: usize,
        team: &Team,
        role: &Role,
        compiled: &Compiled,
        out: &mut Vec<Pulse>,
    ) {
        let mut ready = Time::default();
        let mut window = None;
        let mut uses = 0;
        let mut tones = std::collections::VecDeque::new();
        let mut trials = std::collections::VecDeque::new();
        let count = compiled.replay.targets.len();
        for (index, h) in role
            .hits
            .iter()
            .enumerate()
            .filter(|(_, h)| h.on && self.attack.accepts(h.kind))
        {
            let origin = h.at;
            let t = origin.time;
            if t < ready {
                continue;
            }
            match self.name {
                "DebateClub" if role.cast(Kind::Skill, origin, 15000).is_none() => continue,
                "SkywardBlade" if role.cast(Kind::Burst, origin, 12000).is_none() => continue,
                "SkywardPride" => {
                    let Some(cast) = role.cast(Kind::Burst, origin, 20000) else {
                        continue;
                    };
                    if window != Some(cast) {
                        window = Some(cast);
                        uses = 0;
                    }
                    if uses >= 8 {
                        continue;
                    }
                    uses += 1;
                }
                _ => (),
            }
            let probability = if self.chance == 1. {
                ready = t + self.cooldown;
                if self.name == "TheFlute" {
                    while tones.front().is_some_and(|&end| end <= t) {
                        tones.pop_front();
                    }
                    tones.push_back(t + Time::ms(30000));
                    if tones.len() < 5 {
                        continue;
                    }
                    tones.clear();
                }
                1.
            } else {
                // Successes in the preceding cooldown interval are mutually
                // exclusive. Their mass is exactly the unavailable fraction.
                while trials.front().is_some_and(|&(end, _)| end <= t) {
                    trials.pop_front();
                }
                let busy: f64 = trials.iter().map(|&(_, p)| p).sum();
                let probability = (1. - busy).max(0.) * self.chance;
                trials.push_back((t + self.cooldown, probability));
                if probability <= 0. {
                    continue;
                }
                probability
            };
            let mut push = |delay: Time, target: Option<usize>| {
                let time = t + delay;
                if time > compiled.end
                    || time == compiled.end && team.rotation.axis.end_hit == EndHit::Exclude
                {
                    return;
                }
                let at = Position {
                    time,
                    step: origin.step + 32,
                    ..origin
                };
                let snapshot = (delay != Time::default()).then_some(Position { time: t, ..at });
                let cryo = matches!(
                    self.name,
                    "SnowTombedStarsilver" | "DragonspineSpear" | "Frostbearer"
                )
                .then_some(1.6 + 0.4 * team.profiles[i].weapon.refine as f64);
                out.push(Pulse {
                    role: i,
                    name: self.name,
                    label: self.label,
                    at,
                    snapshot,
                    target,
                    probability,
                    origin: index,
                    ratio: self.ratio,
                    cryo,
                    hp: self.name == "AshGravenDrinkingHorn",
                    fixed: None,
                });
            };
            match self.name {
                "SkywardAtlas" => {
                    for j in 1..=6 {
                        push(Time::frames(147 * j + 10), Some(0));
                    }
                }
                "EyeOfPerception" => {
                    let mut ready = [Time::default(); 5];
                    for bounce in 0..5 {
                        let elapsed = Time::frames(10 * bounce);
                        let Some(target) = ready[..count.min(5)].iter().position(|&t| t <= elapsed)
                        else {
                            break;
                        };
                        ready[target] = elapsed + Time::ms(600);
                        push(Time::frames(10 * (bounce + 1)), Some(target));
                    }
                }
                "TheFlute" | "AshGravenDrinkingHorn" => push(Time::default(), None),
                "SwordOfNarzissenkreuz" => push(Time::ms(100), None),
                _ => push(Time::frames(1), None),
            }
        }
    }
}

pub(super) fn compile(team: &Team, facts: &Facts, compiled: &Compiled) -> Vec<Pulse> {
    let mut out = vec![];
    for (i, role) in facts.roles.iter().enumerate() {
        if let Some(spec) = Recipe::new(team, i) {
            spec.collect(i, team, role, compiled, &mut out);
        }
    }
    out.sort_by_key(|e| e.at);
    out
}

impl Pulse {
    pub(crate) fn bubble((time, role, total): (Time, usize, f64)) -> Self {
        Self {
            role,
            name: "OceanHuedClam",
            label: "海染砗磲·海染泡沫",
            at: Position {
                time,
                root: i32::MIN,
                order: i32::MIN,
                step: 0,
            },
            snapshot: None,
            target: None,
            probability: 1.,
            origin: 0,
            ratio: 0.,
            cryo: None,
            hp: false,
            fixed: Some(0.9 * total.min(30000.)),
        }
    }
}

impl Rules {
    fn status(&self, compiled: &Compiled, at: Position, target: usize) -> HitStatus {
        let mut aura = crate::timeline::Target::default();
        for e in compiled
            .replay
            .events
            .iter()
            .rev()
            .filter(|e| e.at < at && e.targets.contains(&target))
        {
            if let EventKind::Application { after, .. } = e.kind {
                aura = after;
                aura.advance(e.at.time, at.time);
                break;
            }
            if let Some(status) = e.before.iter().find(|s| s.target == target) {
                aura = status.aura;
                aura.advance(e.at.time, at.time);
                break;
            }
        }
        let omen_bonus = compiled
            .replay
            .omen
            .iter()
            .rev()
            .find(|o| o.target == target && o.start <= at.time && at.time < o.end)
            .map_or(0., |o| o.bonus);
        let stellar = compiled.special_at(at).map_or(0., |s| s.physical_res_minus);
        let physical_res_minus = self.physical(target, at, stellar);
        let ice = self
            .elements
            .iter()
            .filter(|&&e| e == Element::Cryo)
            .count()
            >= 2;
        HitStatus {
            target,
            aura,
            omen_bonus,
            physical_res_minus,
            blizzard_crit: aura.blizzard_crit(),
            resonance_crit: if ice && aura.cryo_affected() {
                0.15
            } else {
                0.
            },
            pyro_electro_res_minus: 0.,
        }
    }

    pub(crate) fn factors(
        &self,
        team: &Team,
        compiled: &Compiled,
        pulse: &Pulse,
        target: usize,
        source: &[Panel; 4],
    ) -> (Breakdown, Panel) {
        let i = pulse.role;
        let profile = &team.profiles[i];
        let mut p = source[i].clone();
        let status = self.status(compiled, pulse.at, target);
        let fixed = pulse.fixed.is_some();
        if !fixed {
            self.target(
                source,
                &mut p,
                i,
                pulse.at,
                &status,
                Element::Physical,
                None,
            );
            p.add("resonance", CriticalRate, status.resonance_crit);
        }
        let owner = profile.character.level as f64 + 100.;
        let target_level = profile.enemy_level() + 100.;
        let defense = if fixed {
            1.
        } else {
            owner / (owner + target_level * (1. - p[DefMinus]) * (1. - p[DefPenetration]))
        };
        let resistance = crate::reaction::resistance(
            profile.resistance(Element::Physical)
                - p[ResMinusBase]
                - p[ResMinusPhysical]
                - status.physical_res_minus,
        );
        let ratio = if status.aura.cryo_affected() {
            pulse.cryo.unwrap_or(pulse.ratio)
        } else {
            pulse.ratio
        };
        let scaling = p[if pulse.hp { HP } else { ATK }] * ratio;
        let (rate, damage) = p.attack_crit(Element::Physical);
        (
            Breakdown {
                scaling,
                multiplier: 1.,
                final_multiplier: pulse.probability,
                fixed: pulse.fixed.unwrap_or(0.),
                // The equipment scorer reads bonus_physical alone. General
                // character damage buffs (including Fanfare) do not enter.
                bonus: if fixed { 0. } else { p[PhysicalBonus] },
                defense,
                resistance,
                amplification: 1.,
                critical_rate: if fixed { 0. } else { rate.clamp(0., 1.) },
                critical_damage: if fixed { 0. } else { damage },
            },
            p,
        )
    }
}
