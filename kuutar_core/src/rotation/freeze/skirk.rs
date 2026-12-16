use super::{app, grouped, Attack, Plan, Task, Timer};
use crate::rotation::Resource;
use crate::timeline::{Element, Position, Time};
use serde_json::json;

#[derive(Clone, Copy)]
pub(crate) enum Clock {
    End,
    Pause,
    Drain,
    Expire,
}

#[derive(Default)]
pub(super) struct Skirk {
    /// Tenths keep the 1.4 drain exact even at repeated 0.2 s boundaries.
    units: u16,
    pause: u8,
    next_pause: Option<Time>,
    phase: Option<usize>,
    command: usize,
    burst: Option<usize>,
    rifts: u8,
    used: u8,
    sever: Vec<Time>,
    spent: Option<usize>,
}

fn record(
    p: &mut Plan<'_>,
    i: usize,
    at: Position,
    reason: &str,
    before: u16,
    after: u16,
    stacks: bool,
) {
    let r = &p.roots[i];
    let (key, scale) = if stacks {
        ("极恶技·斩", 1.)
    } else {
        ("蛇之狡谋", 10.)
    };
    p.resources.push(Resource {
        at,
        role: r.role,
        action: r.id().to_owned(),
        reason: reason.to_owned(),
        resource: key.into(),
        before: f64::from(before) / scale,
        after: f64::from(after) / scale,
        enabled: true,
    });
}

fn schedule(p: &mut Plan<'_>, i: usize, time: Time, kind: Clock) {
    let order = match kind {
        Clock::End => 0,
        Clock::Pause => 1,
        Clock::Drain => 2,
        Clock::Expire => 3,
    };
    let root = if matches!(kind, Clock::Expire) {
        i32::MIN
    } else {
        -1
    };
    let at = Position {
        time,
        root,
        order,
        step: 0,
    };
    p.schedule(
        at,
        format!("skirk/{i}/{order}"),
        Task::Freeze(Timer::Skirk(i, kind)),
    );
}

impl Skirk {
    fn close(&mut self, p: &mut Plan<'_>, at: Position) {
        for i in [self.burst.take(), self.phase.take()].into_iter().flatten() {
            if p.windows[i].end >= at.time {
                p.windows[i].end = at.time;
                p.windows[i].end_at = Some(at);
            }
        }
    }
    fn exit(&mut self, p: &mut Plan<'_>, at: Position, reason: &str) {
        self.close(p, at);
        record(p, self.command, at, reason, self.units, 0, false);
        self.units = 0;
    }
    pub fn leave(&mut self, p: &mut Plan<'_>, at: Position) {
        if p.covered("skirkPhase", at) {
            self.exit(p, at, "离开七相一闪");
        }
    }
    fn absorb(&mut self, p: &mut Plan<'_>, i: usize) -> u8 {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        let n = r.command.param("absorbedRifts").unwrap_or(0.0) as u8;
        if n == 0 || !c.talent1() {
            return 0;
        }
        let before = self.units;
        self.units = (self.units + 80 * u16::from(n)).min(1000);
        record(p, i, r.at, "吸收裂隙", before, self.units, false);
        if self.pause == 0 {
            let time = r.at.time + Time::ms(150);
            self.next_pause = Some(time);
            schedule(p, i, time, Clock::Pause);
        }
        self.pause = (self.pause + 2 * n).min(6);
        if c.constellation >= 1 {
            for part in 0..n {
                let mut hit = Attack::new(
                    r,
                    format!("c1/{part}"),
                    Time::default(),
                    17,
                    "charged",
                    Element::Cryo,
                )
                .attachment(grouped("skirk.c1", 3, 2500));
                hit.data.at.root += 2;
                p.hit(hit);
            }
        }
        if c.constellation >= 6 {
            let expiry = r.at.time + Time::ms(15000);
            let before = self.sever.len() as u16;
            for _ in 0..n {
                if self.sever.len() == 3 {
                    self.sever.remove(0);
                }
                self.sever.push(expiry);
            }
            record(
                p,
                i,
                r.at,
                "吸收裂隙·获得斩层",
                before,
                self.sever.len() as u16,
                true,
            );
            schedule(p, i, expiry, Clock::Expire);
        }
        n
    }
    pub fn timer(&mut self, p: &mut Plan<'_>, i: usize, at: Position, kind: Clock) {
        match kind {
            Clock::Expire => {
                let before = self.sever.len();
                self.sever.retain(|&t| t != at.time);
                if self.sever.len() != before {
                    record(
                        p,
                        i,
                        at,
                        "斩层到期",
                        before as u16,
                        self.sever.len() as u16,
                        true,
                    );
                }
            }
            Clock::Pause if self.next_pause == Some(at.time) => {
                self.pause -= 1;
                self.next_pause = (self.pause > 0).then_some(at.time + Time::ms(150));
                if let Some(next) = self.next_pause {
                    schedule(p, i, next, Clock::Pause);
                }
            }
            Clock::End if i == self.command && self.phase.is_some() => {
                self.exit(p, at, "七相一闪到期")
            }
            Clock::Drain if i == self.command && self.phase.is_some() => {
                let before = self.units;
                let reason = if self.pause > 0 {
                    "吸收暂停消耗"
                } else {
                    self.units = self.units.saturating_sub(14);
                    "七相自然消耗"
                };
                record(p, i, at, reason, before, self.units, false);
                if self.units == 0 {
                    self.exit(p, at, "资源耗尽·退出七相");
                } else if at.time + Time::ms(200) < p.roots[i].at.time + Time::ms(12500) {
                    schedule(p, i, at.time + Time::ms(200), Clock::Drain);
                }
            }
            _ => {}
        }
    }
    pub fn cast(&mut self, p: &mut Plan<'_>, i: usize) {
        let r = &p.roots[i];
        let c = &p.rotation.characters[r.role];
        let at = r.at;
        if r.is_cast("skill") {
            self.close(p, at);
            let before = self.units;
            self.units = (before + if c.constellation >= 2 { 550 } else { 450 }).min(1000);
            record(p, i, at, "施放元素战技", before, self.units, false);
            if r.name() == "skill.hold" {
                self.absorb(p, i);
            } else {
                self.phase = Some(p.window(r.role, "skirkPhase", at, Time::ms(12500)));
                self.command = i;
                schedule(p, i, at.time + Time::ms(200), Clock::Drain);
                schedule(p, i, at.time + Time::ms(12500), Clock::End);
            }
            return;
        }
        let seven = p.covered("skirkPhase", at);
        if r.name() == "burst" {
            if seven {
                p.completions[i] = at.time;
                self.rifts = self.absorb(p, i);
                self.used = 0;
                if let Some(old) = self.burst {
                    p.windows[old].end = at.time;
                    p.windows[old].end_at = Some(at);
                }
                self.burst = Some(p.window(r.role, "skirkC2", at, Time::ms(12500)));
            } else {
                let cunning = self.units as f64 / 10.0;
                let bonus =
                    (cunning - 50.0).clamp(0.0, if c.constellation >= 2 { 22.0 } else { 12.0 });
                for (part, frame) in [109, 111, 114, 125, 135, 158].into_iter().enumerate() {
                    let key = if part == 5 {
                        "burst/final".to_owned()
                    } else {
                        format!("burst/{part}")
                    };
                    let mut h = Attack::new(
                        r,
                        key,
                        Time::frames(frame),
                        if part == 5 { 16 } else { 15 },
                        "burst",
                        Element::Cryo,
                    )
                    .attachment(grouped("skirk.burst", 3, 2500));
                    h.data.state =
                        json!({"cunning":cunning,"cunningBonus":bonus,"skirkBurst":true});
                    p.hit(h);
                }
                for part in 0..self.sever.len() {
                    let mut h = Attack::new(
                        r,
                        format!("burst/c6/{part}"),
                        Time::ms(200),
                        15,
                        "burst",
                        Element::Cryo,
                    )
                    .attachment(grouped("skirk.burst", 3, 2500));
                    h.data.at.root += 1;
                    h.data.state = json!({"ratio":7.5,"cunning":50,"skirkBurst":true});
                    p.hit(h);
                }
                if !self.sever.is_empty() {
                    record(p, i, at, "爆发消耗斩层", self.sever.len() as u16, 0, true);
                    self.sever.clear();
                }
                record(p, i, at, "元素爆发消耗", self.units, 0, false);
                self.units = 0;
            }
            return;
        }
        let id = r.name();
        let (category, index) = super::normal(id, 5);
        let (skill, parts) = if category == "plunge" {
            (index, 1)
        } else if seven {
            if category == "charged" {
                (14, 3)
            } else {
                (index + 9, [1, 1, 2, 2, 1][index])
            }
        } else {
            (
                index,
                if category == "charged" || index == 2 {
                    2
                } else {
                    1
                },
            )
        };
        for part in 0..parts {
            let mut h = Attack::new(
                r,
                format!("{id}/{part}"),
                Time::default(),
                skill,
                category,
                if seven {
                    Element::Cryo
                } else {
                    Element::Physical
                },
            );
            h.data.talent_share = 1.0 / f64::from(parts);
            h.data.state = json!({"sevenPhase":seven});
            if seven {
                if category != "plunge" {
                    h.application = Some(grouped(&format!("skirk.{category}"), 3, 2500));
                } else if index != 6 {
                    h.application = Some(app(1.0));
                }
            }
            p.hit(h);
        }
        if seven && id == "charged" {
            self.absorb(p, i);
        }
    }

    pub fn before(&mut self, p: &Plan<'_>, h: &mut Attack) {
        let s = &mut h.data;
        let c = &p.rotation.characters[s.role];
        let seven = s.state["sevenPhase"] == true;
        let burst = p.covered("skirkC2", s.at);
        s.params = super::neutral("Skirk");
        s.params["Skirk"]["c2_atk_bonus"] = json!(c.constellation >= 2 && burst);
        let stacks = s.state["cunning"].as_f64().unwrap_or(50.0).floor() as usize;
        s.config =
            json!({"Skirk":{"cunning_stacks":stacks,"seven_phase_mode":false,"void_rift_count":0}});
        if s.category == "plunge" && seven {
            s.state["skill1"] = json!(p.rotation.team_skill2(s.role, &p.encounter.actors));
        }
        if s.category == "normal" && s.state["c6"] != true {
            let bonus = seven && burst && self.used < 10;
            self.used += u8::from(bonus);
            s.state["qBonus"] = json!(bonus);
            s.state["qRifts"] = json!(if burst { self.rifts } else { 0 });
        }
    }
    pub fn after(&mut self, p: &mut Plan<'_>, h: &Attack) {
        let s = &h.data;
        if !matches!(s.index, 11 | 13) || self.sever.is_empty() || !p.covered("skirkPhase", s.at) {
            return;
        }
        let i = p.roots.iter().position(|r| r.id() == s.action).unwrap();
        if self.spent == Some(i) {
            return;
        }
        self.spent = Some(i);
        let before = self.sever.len() as u16;
        self.sever.remove(0);
        record(p, i, s.at, "普通攻击消耗斩层", before, before - 1, true);
        for part in 0..3 {
            let mut h = Attack::new(
                &p.roots[i],
                format!("c6/{part}"),
                Time::default(),
                9,
                "normal",
                Element::Cryo,
            )
            .attachment(grouped("skirk.normal", 3, 2500));
            h.data.at.root += 1;
            h.data.state = json!({"ratio":1.8,"c6":true});
            p.hit(h);
        }
    }
}
