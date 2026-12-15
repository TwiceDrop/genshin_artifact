//! Resolve the health clock once for each artifact candidate. A shot reads
//! eligible party members at release, while its damage reads buffs at impact.
mod qiqi;
use super::{Plan, Result};
use crate::{
    hit::Bound,
    input::{Input, Skill},
    panel::{Panel, Stat::*},
    rotation::{Compiled, Heal, HpDrain, Roll, Window},
    timeline::{Position, Time},
    Failure,
};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Health {
    pub ratios: [f64; 4],
    pub fanfare: f64,
    pub overflow: f64,
    #[serde(skip)]
    pub(super) song_stacks: [Time; 3],
}

impl Default for Health {
    fn default() -> Self {
        Self {
            ratios: [1.; 4],
            fanfare: 0.,
            overflow: 0.,
            song_stacks: [Time::default(); 3],
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Healing {
    pub at: Position,
    pub role: usize,
    pub healing: String,
    pub raw: f64,
    pub applied: f64,
    pub recipients: Vec<usize>,
    pub amounts: Vec<f64>,
    pub overheals: Vec<f64>,
}

#[derive(Default)]
pub(super) struct History {
    initial: Health,
    snapshots: Vec<(Position, Health)>,
    salon: HashMap<(String, String), usize>,
    pub heals: Vec<Healing>,
    pub rolls: Vec<Roll>,
}

impl History {
    fn roll(&mut self, bits: &[bool], probability: f64, key: impl FnOnce() -> String) -> bool {
        if probability <= 0. || probability >= 1. {
            return probability >= 1.;
        }
        let taken = bits.get(self.rolls.len()).copied().unwrap_or(false);
        self.rolls.push(Roll {
            key: key(),
            probability,
            taken,
        });
        taken
    }
    pub fn at(&self, at: Position) -> Health {
        let index = self.snapshots.partition_point(|(time, _)| *time < at);
        if index == 0 {
            self.initial
        } else {
            self.snapshots[index - 1].1
        }
    }
    pub fn eligible(&self, action: &str, part: &str) -> Result<usize> {
        self.salon
            .get(&(action.to_owned(), part.to_owned()))
            .copied()
            .ok_or_else(|| {
                Failure::new(
                    "health",
                    format!("{action}.{part}"),
                    "missing salon release",
                )
            })
    }
}

#[derive(Default)]
pub(super) struct Bindings(Vec<(usize, usize, Bound)>);

impl Bindings {
    pub fn prepare(profiles: &[Input; 4], compiled: &Compiled) -> Result<Self> {
        let mut bindings = Self::default();
        for (role, p) in profiles.iter().enumerate() {
            let indices: &[usize] = match p.character.name.as_str() {
                "Furina" if compiled.windows.iter().any(|w| w.key == "furinaSinger") => &[13],
                "Escoffier" => &[10],
                "Vodyanitsa" => &[10],
                "Linnea" => &[11, 12],
                "Qiqi" => &[13, 14, 18],
                "Diona" => &[14],
                "Alyosha" if p.character.constellation >= 4 => &[13, 14],
                "Alyosha" => &[13],
                _ => continue,
            };
            for &index in indices {
                let config = match p.character.name.as_str() {
                    "Vodyanitsa" => json!({"Vodyanitsa":{"low_hp_heal":false}}),
                    "Furina" => {
                        json!({"Furina":{"hp_above50_count":0,"c6_after_e":false,"c6_pneuma":false}})
                    }
                    _ => json!("NoConfig"),
                };
                let h = Bound::bind(p, &Skill { index, config }, "normal")
                    .map_err(|e| e.at(format!("team.heal[{role}][{index}]")))?;
                bindings.0.push((role, index, h));
            }
        }
        Ok(bindings)
    }

    fn amount(&self, h: &Heal, p: &Panel) -> Result<f64> {
        let outgoing = 1. + p[HealingBonus];
        let index = match h.healing.as_str() {
            "linnea.initial" => 11,
            "linnea.tick" => 12,
            "escoffier.initial" | "vodyanitsa.skill" => 10,
            "escoffier.tick" => return Ok(1.3824 * p[ATK] * outgoing),
            "furina_c6" => return Ok(0.04 * p[HP] * outgoing),
            "furina_a1" => return Ok(0.02 * outgoing),
            "furina_singer" => 13,
            "qiqi.periodic" | "alyosha.c4" | "diona.fog" => 14,
            "qiqi.attack" | "alyosha.a1" => 13,
            "qiqi.talisman" => 18,
            "qiqi.c4" => return Ok(1.8 * p[ATK] * outgoing),
            _ => return Err(Failure::unsupported("team.healing", &h.healing)),
        };
        let (_, _, bound) = self
            .0
            .iter()
            .find(|(r, i, _)| *r == h.role && *i == index)
            .ok_or_else(|| Failure::new("health", &h.action, "missing bound healing skill"))?;
        Ok(bound.calculate(p)?.expectation)
    }
}

enum Task<'a> {
    Start(usize),
    End(usize),
    Drain(&'a HpDrain),
    Healing(&'a Heal),
    Singer(&'a Window),
    Overflow(usize),
    Talisman,
    Contact(&'a crate::rotation::Segment),
    Followup(Heal),
}

type Queue<'a> = BTreeMap<Position, Vec<Task<'a>>>;

fn queue(compiled: &Compiled) -> Queue<'_> {
    let mut q = Queue::new();
    for (i, w) in compiled.windows.iter().enumerate() {
        if w.key == "fanfare" {
            q.entry(w.start).or_default().push(Task::Start(i));
            let end = Position {
                time: w.end,
                root: i32::MIN,
                order: i32::MIN,
                step: 0,
            };
            q.entry(end).or_default().push(Task::End(i));
        }
        if w.key == "furinaSinger" {
            let at = Position {
                time: w.start.time + Time::frames(63),
                root: w.start.root + 40,
                order: 0,
                step: 0,
            };
            if w.covers(at) {
                q.entry(at).or_default().push(Task::Singer(w));
            }
        }
    }
    for drain in &compiled.hp_drains {
        q.entry(drain.at).or_default().push(Task::Drain(drain));
    }
    for heal in &compiled.heals {
        q.entry(heal.at).or_default().push(Task::Healing(heal));
    }
    q
}

impl Plan<'_> {
    pub(crate) fn rotation_rolls(&self) -> usize {
        self.compiled.rolls.len()
    }
    pub(super) fn health(&self, base: &[Panel; 4], detail: bool, bits: &[bool]) -> Result<History> {
        let mut log = History {
            initial: self.team.initial_health(),
            rolls: self.compiled.rolls.clone(),
            ..History::default()
        };
        let mut q = queue(&self.compiled);
        let mut talisman = self
            .role("Qiqi")
            .map(|role| qiqi::Talisman::new(role, &self.team.rotation, &self.compiled, &mut q));
        let party = &self.team.rotation.characters;
        let furina = self.role("Furina");
        let co = furina.map_or(0, |i| party[i].constellation);
        let mut fanfare = None;
        let mut state = log.initial;
        let mut next = false;
        let mut until = Time::default();
        let mut successes = 0;
        while let Some((at, events)) = q.pop_first() {
            if at.time > self.compiled.end {
                break;
            }
            for task in events {
                let before = state;
                match task {
                    Task::Contact(s) => {
                        talisman
                            .as_mut()
                            .unwrap()
                            .on_hit(s, self, &mut q, &mut log, bits);
                        continue;
                    }
                    Task::Talisman => {
                        talisman.as_mut().unwrap().cast(at);
                        continue;
                    }
                    Task::Start(id) => {
                        fanfare = Some(id);
                        state.fanfare = if co >= 1 { 150. } else { 0. };
                        state.overflow = 0.;
                    }
                    Task::End(id) => {
                        if fanfare != Some(id) {
                            continue;
                        }
                        fanfare = None;
                        state.fanfare = 0.;
                        state.overflow = 0.;
                    }
                    Task::Drain(d) => {
                        let mut count = 0;
                        for ratio in &mut state.ratios {
                            if d.current_hp {
                                *ratio *= 1. - d.ratio;
                            } else if *ratio > 0.5 {
                                *ratio -= d.ratio;
                                count += 1;
                            }
                        }
                        if !d.current_hp {
                            log.salon.insert((d.action.clone(), d.part.clone()), count);
                        }
                    }
                    _ => {
                        let panels = self.panels(base, at, state)?;
                        let active = self.compiled.active_at(at);
                        let extra;
                        let h = match task {
                            Task::Healing(h) => h,
                            Task::Followup(ref h) => h,
                            Task::Singer(w) => {
                                let reduction = if party[w.role].talent2() {
                                    (panels[w.role][HP] * 0.000004).min(0.16)
                                } else {
                                    0.
                                };
                                let frames = (120. * (1. - reduction)).round() as u64;
                                let tick = Position {
                                    time: at.time + Time::frames(frames),
                                    ..at
                                };
                                if w.covers(tick) {
                                    q.entry(tick).or_default().push(Task::Singer(w));
                                }
                                extra = Heal {
                                    at,
                                    role: w.role,
                                    action: "furinaSinger".into(),
                                    healing: "furina_singer".into(),
                                    recipients: vec![active],
                                };
                                &extra
                            }
                            Task::Overflow(role) => {
                                next = false;
                                extra = Heal {
                                    at,
                                    role,
                                    action: "furina.a1".into(),
                                    healing: "furina_a1".into(),
                                    recipients: vec![0, 1, 2, 3],
                                };
                                &extra
                            }
                            _ => unreachable!(),
                        };
                        let snapshot;
                        let source = if let Some(t) = qiqi::snapshot(h, &self.compiled) {
                            snapshot = self.panels(base, t, log.at(t))?;
                            &snapshot[h.role]
                        } else {
                            &panels[h.role]
                        };
                        let mut amount = self.healing.amount(h, source)?;
                        if h.healing == "escoffier.initial" {
                            successes = 0;
                        }
                        if h.healing == "escoffier.tick"
                            && party[h.role].constellation >= 4
                            && successes < 7
                        {
                            let probability = source[CriticalRate].clamp(0., 1.);
                            let taken = log.roll(bits, probability, || {
                                format!(
                                    "health.escoffier.c4/{}/{}/{}",
                                    self.team.rotation.axis.members[h.role].slot,
                                    h.action,
                                    h.at.time.ticks()
                                )
                            });
                            if taken {
                                amount *= 2.;
                                successes += 1;
                            }
                        }
                        let incoming = furina.map_or(0., |role| {
                            state.fanfare * (party[role].skill3 + 1) as f64 * 0.0001
                        });
                        let mut amounts = Vec::new();
                        let mut overheals = Vec::new();
                        let mut surplus = false;
                        let lowest = if matches!(&*h.healing, "qiqi.c4" | "alyosha.c4") {
                            let mut order = h.recipients.clone();
                            order.sort_by_key(|&i| &self.team.rotation.axis.members[i].slot);
                            Some(order.into_iter().fold(h.role, |best, i| {
                                if state.ratios[i] < state.ratios[best] {
                                    i
                                } else {
                                    best
                                }
                            }))
                        } else {
                            None
                        };
                        for &recipient in &h.recipients {
                            let target = &panels[recipient];
                            let max = target[HP];
                            let ratio = &mut state.ratios[recipient];
                            let mut raw = if lowest.is_some_and(|i| recipient != i) {
                                0.
                            } else {
                                amount
                            };
                            if h.healing == "furina_a1" {
                                raw *= max;
                            }
                            if h.healing == "vodyanitsa.skill" && party[h.role].constellation >= 4 {
                                if *ratio < 0.4 {
                                    raw *= 1.5;
                                } else {
                                    state.song_stacks.rotate_left(1);
                                    state.song_stacks[2] = at.time + Time::ms(6000);
                                }
                            }
                            let herald = if self
                                .compiled
                                .covered(&format!("qiqi.incoming/{recipient}"), at)
                            {
                                0.2
                            } else {
                                0.
                            };
                            raw *= 1. + incoming + target[IncomingHealingBonus] + herald;
                            let applied = raw.min((1. - *ratio) * max);
                            *ratio = (*ratio + applied / max).min(1.);
                            if recipient == active && raw > applied {
                                surplus = true;
                            }
                            if detail {
                                amounts.push(applied);
                                overheals.push(raw - applied);
                            }
                        }
                        if let Some(role) = furina.filter(|&i| party[i].talent1()) {
                            let trigger = h.role != role && surplus;
                            if trigger {
                                until = at.time + Time::ms(4000);
                            }
                            let tick = Position {
                                time: at.time + Time::ms(2000),
                                order: i32::MAX,
                                ..at
                            };
                            if !next && (trigger || h.healing == "furina_a1") && tick.time <= until
                            {
                                next = true;
                                q.entry(tick).or_default().push(Task::Overflow(role));
                            }
                        }
                        if detail {
                            log.heals.push(Healing {
                                at,
                                role: h.role,
                                healing: h.healing.clone(),
                                raw: amounts.iter().chain(&overheals).sum(),
                                applied: amounts.iter().sum(),
                                recipients: h.recipients.clone(),
                                amounts,
                                overheals,
                            });
                        }
                    }
                }
                if fanfare.is_some() {
                    let change: f64 = state
                        .ratios
                        .into_iter()
                        .zip(before.ratios)
                        .map(|(a, b)| (a - b).abs())
                        .sum();
                    let points = state.fanfare
                        + state.overflow
                        + 100. * change * if co >= 2 { 3.5 } else { 1. };
                    state.fanfare = points.min(if co >= 1 { 400. } else { 300. });
                    state.overflow = if co >= 2 {
                        (points - 400.).clamp(0., 400.)
                    } else {
                        0.
                    };
                }
                log.snapshots.push((at, state));
            }
        }
        Ok(log)
    }
}
