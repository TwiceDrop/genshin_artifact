//! Resolve the health clock once for each artifact candidate. A shot reads
//! eligible party members at release, while its damage reads buffs at impact.
mod qiqi;
use super::{Plan, Result};
use crate::{
    equipment::axis::recovery::{self, Change},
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
    #[serde(skip)]
    pub(crate) equipment: [crate::equipment::axis::Vitals; 4],
}

impl Default for Health {
    fn default() -> Self {
        Self {
            ratios: [1.; 4],
            fanfare: 0.,
            overflow: 0.,
            song_stacks: [Time::default(); 3],
            equipment: Default::default(),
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
    pub(super) snapshots: Vec<(Position, Health)>,
    salon: HashMap<(String, String), usize>,
    pub heals: Vec<Healing>,
    pub rolls: Vec<Roll>,
    pub recordings: crate::equipment::axis::recovery::Recordings,
    pub(super) royal: HashMap<(usize, usize), f64>,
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
        let index = match h.healing.as_str() {
            "linnea.initial" => 11,
            "linnea.tick" => 12,
            "escoffier.initial" | "vodyanitsa.skill" => 10,
            "escoffier.tick" => return Ok(1.3824 * p[ATK]),
            "furina_c6" => return Ok(0.04 * p[HP]),
            "furina_a1" => return Ok(0.02),
            "traveling_doctor" => return Ok(0.20 * p[HP]),
            "prototype_amber" => return Ok(0.),
            "furina_singer" => 13,
            "qiqi.periodic" | "alyosha.c4" | "diona.fog" => 14,
            "qiqi.attack" | "alyosha.a1" => 13,
            "qiqi.talisman" => 18,
            "qiqi.c4" => return Ok(1.8 * p[ATK]),
            _ => return Err(Failure::unsupported("team.healing", &h.healing)),
        };
        let (_, _, bound) = self
            .0
            .iter()
            .find(|(r, i, _)| *r == h.role && *i == index)
            .ok_or_else(|| Failure::new("health", &h.action, "missing bound healing skill"))?;
        // The single skill includes outgoing healing. The team shares an
        // additive multiplier with the recipient, so read the base once.
        if p[HealingBonus] == 0. {
            return Ok(bound.calculate(p)?.expectation);
        }
        let mut neutral = p.clone();
        neutral.add("team.healing", HealingBonus, -p[HealingBonus]);
        Ok(bound.calculate(&neutral)?.expectation)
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
    Gear(usize, Change),
    Royal(usize),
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
        self.equipment.changes(&self.compiled, |at, i, change| {
            q.entry(at).or_default().push(Task::Gear(i, change));
        });
        self.equipment
            .heals(self.team, base, self.compiled.end, |heal| {
                q.entry(heal.at).or_default().push(Task::Followup(heal));
            });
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
        let mut sword_ready = [Time::default(); 4];
        let mut royal = self
            .role("Escoffier")
            .filter(|&i| party[i].constellation >= 4)
            .and_then(|i| self.equipment.royal(i).map(|counter| (i, counter)));
        if let Some((i, _)) = royal {
            for (index, e) in self.compiled.replay.events.iter().enumerate() {
                if e.role == i && e.is_character_hit() {
                    q.entry(e.at).or_default().push(Task::Royal(index));
                }
            }
        }
        while let Some((at, events)) = q.pop_first() {
            if at.time > self.compiled.end {
                break;
            }
            for task in events {
                let before = state;
                match task {
                    Task::Royal(index) => {
                        let (i, counter) = royal.as_mut().unwrap();
                        let e = &self.compiled.replay.events[index];
                        let s = self.compiled.segment(e).unwrap();
                        let sample = s.snapshot.unwrap_or(e.at);
                        let source = self.panels_at(
                            base,
                            sample,
                            if s.snapshot.is_some() {
                                log.at(sample)
                            } else {
                                state
                            },
                            s.snapshot
                                .unwrap_or_else(|| self.equipment.time(s.at, index)),
                        )?;
                        for (j, status) in e.before.iter().enumerate() {
                            let mut p = source[*i].clone();
                            self.freeze_hit(&mut p, &source, s, e, j, state);
                            p.add("resonance", CriticalRate, status.resonance_crit);
                            self.equipment.target(
                                &source,
                                &mut p,
                                *i,
                                e.at,
                                status,
                                s.element,
                                s.model.as_deref(),
                            );
                            log.royal.insert((index, j), counter.contact(&p, s));
                        }
                        continue;
                    }
                    Task::Gear(i, change) => match change {
                        Change::Share(key) => {
                            let source = &self.panels(base, at, state)?[i];
                            state.equipment[i].share(
                                at,
                                key,
                                source,
                                self.team.profiles[i].weapon.refine,
                            );
                        }
                        Change::Theme => {
                            let mode = self
                                .team
                                .widsith_mode
                                .as_ref()
                                .map_or("average", |v| v[i].as_str());
                            let theme = match mode {
                                "t1_rate" => 1,
                                "t2_rate" => 2,
                                "t3_rate" => 3,
                                "average" => {
                                    // Conditional binary choices preserve three equal outcomes
                                    // and make later conversion and healing reads correlated.
                                    let key = |n| {
                                        format!("equipment.widsith/{i}/{}/{n}", at.time.ticks())
                                    };
                                    if log.roll(bits, 1. / 3., || key(1)) {
                                        1
                                    } else if log.roll(bits, 0.5, || key(2)) {
                                        2
                                    } else {
                                        3
                                    }
                                }
                                _ => {
                                    return Err(Failure::unsupported(
                                        format!("team.widsith_mode[{i}]"),
                                        mode,
                                    ))
                                }
                            };
                            state.equipment[i].theme(at, theme);
                        }
                        Change::Marks => state.equipment[i].consume(at),
                        Change::Bond(ratio) => {
                            let max = self.panels(base, at, state)?[i][HP];
                            state.equipment[i].bond(at, max, ratio);
                        }
                        Change::Sword { black, event } => {
                            if at.time < sword_ready[i] {
                                continue;
                            }
                            let e = &self.compiled.replay.events[event];
                            if black {
                                let s = self.compiled.segment(e).unwrap();
                                let source = self.panels(base, e.at, state)?;
                                let mut p = source[i].clone();
                                let status = &e.before[0];
                                self.equipment.target(
                                    &source,
                                    &mut p,
                                    i,
                                    e.at,
                                    status,
                                    s.element,
                                    s.model.as_deref(),
                                );
                                let category = if s.category == "normal" {
                                    CriticalNormalAttack
                                } else {
                                    CriticalChargedAttack
                                };
                                let chance = (p.attack_crit(s.element).0
                                    + p[category]
                                    + status.resonance_crit)
                                    .clamp(0., 1.);
                                if !log.roll(bits, chance, || {
                                    format!("equipment.black_sword/{i}/{}", e.id)
                                }) {
                                    continue;
                                }
                            }
                            sword_ready[i] = at.time + Time::ms(if black { 5000 } else { 8000 });
                            q.entry(at).or_default().push(Task::Followup(Heal {
                                at,
                                role: i,
                                action: e.action.clone(),
                                healing: if black { "black_sword" } else { "isshin" }.into(),
                                recipients: vec![i],
                            }));
                            continue;
                        }
                    },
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
                        let mut amount = match h.healing.as_str() {
                            "black_sword" => {
                                source[ATK]
                                    * (0.5 + 0.1 * self.team.profiles[h.role].weapon.refine as f64)
                            }
                            "isshin" => source[ATK],
                            _ => self.healing.amount(h, source)?,
                        };
                        if h.healing == "escoffier.initial" {
                            successes = 0;
                        }
                        if h.healing == "escoffier.tick"
                            && party[h.role].constellation >= 4
                            && successes < 7
                        {
                            let probability = royal.as_ref().map_or_else(
                                || source[CriticalRate].clamp(0., 1.),
                                |(_, counter)| counter.probability(source[CriticalRate]),
                            );
                            let taken = log.roll(bits, probability, || {
                                format!(
                                    "health.escoffier.c4/{}/{}/{}",
                                    self.team.rotation.axis.members[h.role].slot,
                                    h.action,
                                    h.at.time.ticks()
                                )
                            });
                            if let Some((_, counter)) = &mut royal {
                                counter.observe_heal(source[CriticalRate], taken);
                            }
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
                        let mut total = 0.;
                        let mut recipients = [false; 4];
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
                            if h.healing == "prototype_amber" {
                                raw = max
                                    * (0.035
                                        + 0.005 * self.team.profiles[h.role].weapon.refine as f64);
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
                            raw *= 1.
                                + source[HealingBonus]
                                + incoming
                                + target[IncomingHealingBonus]
                                + herald;
                            raw = state.equipment[recipient].absorb(at, max, raw);
                            recipients[recipient] = raw > 0.;
                            total += raw;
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
                        log.recordings.record(source, h.role, at, total);
                        if total > 0. {
                            recovery::healed(&mut state.equipment, at, h.role, recipients);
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
                self.equipment
                    .health(base, &mut state, &before, at, self.compiled.active_at(at));
                log.snapshots.push((at, state));
            }
        }
        Ok(log)
    }
}
