use super::{grouped, Attack, Plan, Tag, Timer, DIRECT};
use crate::rotation::runtime::Task;
use crate::special::{SpecialEvent, SpecialKind};
use crate::timeline::{Element, Engine, Event, Position, Time};
use serde_json::json;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Phase {
    Summon,
    Mega,
    Attack(usize),
}

pub(super) fn seed(p: &mut Plan<'_>, i: usize) {
    let r = &p.roots[i];
    if r.is_cast("burst") {
        for n in 0..13 {
            let t = r.at.time + Time::ms(1600 + n * 1000);
            let at = Position {
                time: t,
                root: r.at.root + 10,
                ..r.at
            };
            p.schedule(
                at,
                format!("{}/heal/{n}", r.id()),
                Task::Heal(
                    i,
                    if n == 0 {
                        "linnea.initial"
                    } else {
                        "linnea.tick"
                    },
                    n == 0,
                ),
            );
        }
    }
    if r.name() != "skill.refresh"
        || p.roots[..i]
            .iter()
            .any(|a| a.role == r.role && (a.is_cast("skill") || a.is_cast("burst")))
    {
        return;
    }
    // A refresh inherits an already present Lumi. These timings come from
    // the registered warm-start cadence, measured from the start of combat.
    for n in 0.. {
        let time = Time::ms(1500 + 5300 * n);
        if !p.inside(time) {
            break;
        }
        let at = Position {
            time,
            root: r.at.root + 20,
            ..r.at
        };
        p.hit(
            Attack::new(
                r,
                format!("hammer/{n}"),
                Time::default(),
                9,
                "skill",
                Element::Geo,
            )
            .at(at)
            .model(DIRECT)
            .tag(Tag::Hammer { warm: true }),
        );
    }
    let mut t = 3000;
    for n in 0.. {
        if !p.inside(Time::ms(t)) {
            break;
        }
        for part in 0..2 {
            let at = Position {
                time: Time::ms(t + part * 300),
                root: r.at.root + 20,
                ..r.at
            };
            p.hit(
                Attack::new(
                    r,
                    format!("pummeler/{n}/{part}"),
                    Time::default(),
                    8,
                    "skill",
                    Element::Geo,
                )
                .at(at)
                .attachment(grouped("linnea.pummeler", 3, 2500))
                .tag(Tag::Hammer { warm: true }),
            );
        }
        t += if n % 2 == 0 || n == 5 { 2500 } else { 3000 };
    }
}

#[derive(Default)]
pub(super) struct Linnea {
    pub role: usize,
    warm: bool,
    until: Time,
    chain: Time,
    window: Option<usize>,
    presses: usize,
    source: usize,
    heavy: bool,
    serial: usize,
}

impl Linnea {
    pub fn new(p: &mut Plan<'_>, role: usize) -> Self {
        let first = p
            .roots
            .iter()
            .find(|r| r.role == role && (r.is_cast("skill") || r.is_cast("burst")));
        let mut state = Self {
            role,
            heavy: true,
            ..Self::default()
        };
        if let Some(r) = first.filter(|r| r.name() == "skill.refresh") {
            state.warm = true;
            state.stay(
                p,
                Position {
                    time: Time::default(),
                    ..r.at
                },
                Time::ms(25000),
            );
        }
        state
    }
    fn stay(&mut self, p: &mut Plan<'_>, at: Position, until: Time) {
        self.until = until;
        if let Some(i) = self.window.filter(|&i| p.windows[i].end >= at.time) {
            p.windows[i].end = until;
        } else if until > at.time {
            self.window = Some(p.window(self.role, "露米", at, until - at.time));
        }
    }
    fn schedule(&self, p: &mut Plan<'_>, at: Position, delay: Time, phase: Phase) {
        let at = Position {
            time: at.time + delay,
            step: at.step + 1,
            ..at
        };
        p.schedule(
            at,
            format!("linnea/{}/{phase:?}", self.source),
            Task::Timer(Timer::Lumi(self.source, phase)),
        );
    }
    fn summon(&mut self, p: &mut Plan<'_>, at: Position, delay: Time, phase: usize, cages: bool) {
        self.warm = false;
        self.heavy = true;
        self.stay(p, at, at.time + Time::ms(25000));
        self.schedule(p, at, delay, Phase::Attack(if cages { phase } else { 0 }));
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, e: &mut Engine<'_>, i: usize) {
        let r = &p.roots[i];
        let at = r.at;
        let expires = at.time + Time::ms(25000);
        if r.is_cast("burst") {
            if at.time < self.until {
                self.stay(p, at, expires);
            } else {
                self.source = i;
                self.serial = 0;
                self.summon(p, at, Time::frames(214), 1, e.special.state().moon_cages);
            }
            return;
        }
        if !r.is_cast("skill") {
            return;
        }
        if r.name() == "skill.refresh" && self.warm && at.time < self.until {
            self.stay(p, at, expires);
            e.special.grant_linnea_skill();
            return;
        }
        self.source = i;
        self.serial = 0;
        let mega = r.name() == "skill.mega";
        let chain = at.time < self.chain || mega;
        self.chain = at.time + Time::ms(600);
        if chain {
            self.presses += 1;
            if mega && self.presses == 1 {
                e.special.grant_linnea_skill();
            }
            if self.presses >= 3 || mega {
                self.warm = false;
                self.heavy = false;
                self.chain = Time::default();
                self.stay(p, at, expires);
                self.schedule(p, at, Time::frames(50), Phase::Mega);
                self.schedule(p, at, Time::frames(98), Phase::Attack(0));
                return;
            }
        } else {
            self.presses = 0;
            self.warm = false;
            self.stay(p, at, at.time);
            e.special.grant_linnea_skill();
        }
        self.schedule(p, at, Time::ms(600), Phase::Summon);
    }
    pub fn timer(
        &mut self,
        p: &mut Plan<'_>,
        at: Position,
        index: usize,
        phase: Phase,
        cages: bool,
    ) {
        if index != self.source {
            return;
        }
        if matches!(phase, Phase::Summon) {
            self.summon(
                p,
                at,
                Time::frames(122),
                if self.presses > 0 { 1 } else { 2 },
                cages,
            );
            return;
        }
        if at.time >= self.until {
            return;
        }
        let sequence = match phase {
            Phase::Attack(n) => n,
            _ => 0,
        };
        let skill = if matches!(phase, Phase::Mega) {
            10
        } else if self.heavy && sequence == 2 {
            9
        } else {
            8
        };
        for part in 0..if skill == 8 { 2 } else { 1 } {
            let impact = Position {
                time: at.time + Time::frames(21 * part),
                step: at.step + 2,
                ..at
            };
            let h = Attack::new(
                &p.roots[index],
                format!("lumi/{}/{part}", self.serial),
                Time::default(),
                skill,
                "skill",
                Element::Geo,
            )
            .at(impact)
            .tag(Tag::Hammer { warm: false });
            p.hit(if skill == 8 {
                h.attachment(grouped("linnea.pummeler", 3, 2500))
            } else {
                h.model(DIRECT)
            });
        }
        self.serial += 1;
        if skill != 10 {
            let frames = if self.heavy {
                [62, 122, 90][sequence]
            } else {
                120
            };
            self.schedule(
                p,
                at,
                Time::frames(frames),
                Phase::Attack(if self.heavy && cages {
                    (sequence + 1) % 3
                } else {
                    0
                }),
            );
        }
    }
    pub fn before(&self, h: &mut Attack) -> bool {
        if h.data.role == self.role {
            if matches!(h.tag, Tag::Hammer { warm: true })
                && (!self.warm || h.data.at.time >= self.until)
            {
                return false;
            }
            h.data.config =
                json!({"Linnea":{"c1_record_mooncrystallize_rate":0,"c1_record_mega_layers":0}});
            h.data.params = json!({"Linnea":{"talent1_enabled":false,"talent2_mode":0,"talent3_enabled":false,
                "c1_record_mooncrystallize_rate":0,"c1_record_mega_layers":0,"c2_geo_hydro_crit_damage_rate":0,
                "c2_mega_crit_damage_rate":0,"c4_mode":0,"c4_rate":0,"c6_full_moon":false}});
        }
        true
    }
    pub fn impact(&self, p: &Plan<'_>, engine: &mut Engine<'_>, first: usize) {
        let hit = engine.events[first..]
            .iter()
            .find(|e| e.is_character_hit())
            .unwrap();
        let contributors: Vec<_> = p
            .encounter
            .actors
            .iter()
            .enumerate()
            .filter_map(|(i, el)| matches!(el, Element::Hydro | Element::Geo).then_some(i))
            .collect();
        let source = SpecialEvent {
            id: hit.id.clone(),
            parent: hit.id.clone(),
            at: hit.at,
            role: self.role,
            targets: vec![hit.targets[0]],
            kind: SpecialKind::Harmony {
                contributors: contributors.clone(),
            },
        };
        engine.special.projectiles(&source, &contributors);
    }
    pub fn harmony(&self, p: &mut Plan<'_>, e: &Event) {
        if p.rotation.characters[self.role].constellation >= 2 {
            p.window(
                self.role,
                "莉奈娅·二命",
                Position {
                    step: e.at.step + 1,
                    ..e.at
                },
                Time::ms(8000),
            );
        }
        if p.rotation.characters[self.role].constellation >= 4 {
            p.window(
                self.role,
                "莉奈娅·四命",
                Position {
                    step: e.at.step + 2,
                    ..e.at
                },
                Time::ms(5000),
            );
        }
    }
}
