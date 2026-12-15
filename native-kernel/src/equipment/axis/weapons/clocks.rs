//! Counters which need a sequence of different event types. Merge sorted
//! clocks without constructing a new history for each candidate or sample.
use super::{
    flag, spaced, within, Element, Facts, Kind::*, ManualReaction, Position, Reaction, Time,
};

fn merge<T>(
    left: impl Iterator<Item = (Position, T)>,
    right: impl Iterator<Item = (Position, T)>,
) -> impl Iterator<Item = (Position, T)> {
    let mut a = left.peekable();
    let mut b = right.peekable();
    std::iter::from_fn(move || match (a.peek(), b.peek()) {
        (Some(l), Some(r)) if l.0 <= r.0 => a.next(),
        (_, Some(_)) => b.next(),
        _ => a.next(),
    })
}

fn decay(n: u64, now: Time, start: Time, step: u64) -> u64 {
    n.saturating_sub((now - start).ticks() / Time::ms(step).ticks())
}

impl Facts {
    pub(in crate::equipment::axis) fn peaks(
        &self,
        i: usize,
    ) -> impl Iterator<Item = Position> + '_ {
        spaced(
            self.roles[i]
                .hits
                .iter()
                .filter(|h| matches!(h.kind, Normal | Plunge))
                .map(|h| h.at),
            100,
        )
    }

    pub(super) fn haran(&self, i: usize, at: Position) -> f64 {
        let mut throws = 0;
        let mut ready = Time::default();
        let mut current = 0;
        let mut until = Time::default();
        for (t, r) in self.casts.iter().copied().take_while(|(t, _)| *t < at) {
            if r == i {
                current = throws;
                until = t.time + Time::ms(8000);
                ready = Time::default();
                throws = 0;
            } else if ready <= t.time {
                throws = (throws + 1).min(2);
                ready = t.time + Time::ms(300);
            }
        }
        if at.time < until {
            current as f64
        } else {
            0.
        }
    }

    pub(super) fn foliar(&self, i: usize, at: Position) -> f64 {
        let mut until = Time::default();
        let mut left = 0;
        for h in self.roles[i].hits.iter().take_while(|h| h.at <= at) {
            if h.kind == Normal && h.at.time >= until {
                until = h.at.time + Time::ms(12000);
                left = 28;
            } else if matches!(h.kind, Normal | Skill) && h.at.time < until && left > 0 {
                left -= 1;
                if h.at == at {
                    return 1.;
                }
            }
        }
        0.
    }

    pub(super) fn verdict(&self, i: usize, at: Position) -> f64 {
        let clear = self.roles[i]
            .hits(Skill)
            .rev()
            .map(|p| p.time + Time::ms(200))
            .find(|&t| t <= at.time)
            .unwrap_or_default();
        self.reactions
            .iter()
            .filter(|h| {
                matches!(h.kind, Reaction::Manual(ManualReaction::Crystallize(_)))
                    && h.at.time >= clear
                    && within(h.at, at, 15000)
            })
            .count()
            .min(2) as f64
    }

    pub(super) fn wolf(&self, i: usize, at: Position) -> f64 {
        let role = &self.roles[i];
        let attacks = role
            .hits
            .iter()
            .filter(|h| h.on && h.kind == Normal)
            .map(|h| (h.at, 1));
        let commands = role
            .commands
            .iter()
            .filter(|(_, k)| matches!(k, Skill | Charged))
            .map(|&(t, _)| (t, 2));
        let mut ready = Time::default();
        let mut until = Time::default();
        let mut n = 0;
        for (h, gain) in merge(commands, attacks).take_while(|(p, _)| *p < at) {
            if h.time < ready {
                continue;
            }
            n = (gain + if h.time < until { n } else { 0 }).min(4);
            ready = h.time + Time::ms(10);
            until = h.time + Time::ms(4000);
        }
        if at.time < until {
            n as f64
        } else {
            0.
        }
    }

    pub(super) fn suns(&self, i: usize, at: Position) -> f64 {
        let role = &self.roles[i];
        let casts = role
            .commands
            .iter()
            .filter(|(_, k)| matches!(k, Skill | Burst))
            .map(|&(t, _)| (t, true));
        let hits = role
            .hits
            .iter()
            .filter(|h| {
                h.on && matches!(h.kind, Normal | Charged) && h.element != Element::Physical
            })
            .map(|h| (h.at, false));
        let mut ready = Time::default();
        let mut delay = Time::default();
        let mut until = Time::default();
        let mut left = 0;
        for (p, cast) in merge(casts, hits).take_while(|(p, _)| *p < at) {
            if cast {
                if p.time >= ready {
                    ready = p.time + Time::ms(10000);
                    until = p.time + Time::ms(6000);
                    left = 3;
                }
            } else if p.time >= delay && p.time < until && left > 0 {
                until = until + Time::ms(2000);
                left -= 1;
                delay = p.time + Time::ms(1000);
            }
        }
        flag(at.time < until)
    }

    pub(super) fn spine(&self, i: usize, at: Position) -> f64 {
        let mut n = 0;
        let mut active = self.first;
        let mut t = Time::ms(4000);
        for s in self.switches.iter().filter(|s| s.at <= at) {
            while t < s.at.time {
                if active == i {
                    n += 1;
                }
                t = t + Time::ms(4000);
            }
            active = s.to;
        }
        if active == i && t <= at.time {
            n += 1 + (at.time - t).ticks() / Time::ms(4000).ticks();
        }
        n.min(5) as f64
    }

    fn periods(&self, i: usize, at: Position) -> impl Iterator<Item = (bool, Time)> + '_ {
        let mut front = self.first == i;
        let mut start = Time::default();
        self.switches
            .iter()
            .filter(move |s| (s.to == i || s.from == i) && s.at < at)
            .map(|s| s.at.time)
            .chain(std::iter::once(at.time))
            .map(move |t| {
                let interval = (front, t - start);
                front = !front;
                start = t;
                interval
            })
    }

    pub(super) fn jade(&self, i: usize, at: Position) -> f64 {
        let mut live = false;
        for (on, duration) in self.periods(i, at) {
            if on && duration >= Time::ms(10000) {
                live = false;
            }
            if !on && duration > Time::ms(5000) {
                live = true;
            }
        }
        flag(live)
    }

    pub(super) fn alley(&self, i: usize, at: Position) -> f64 {
        let mut n = 0u64;
        for (on, duration) in self.periods(i, at) {
            let sec = duration.ticks() / 3000;
            n = if on {
                n.saturating_sub(sec.saturating_sub(3) * 2)
            } else {
                (n + sec).min(10)
            };
        }
        n as f64
    }

    pub(super) fn fruit(&self, i: usize, at: Position) -> f64 {
        let mut n = 0;
        let mut last = Time::default();
        for t in spaced(self.own(i).map(|h| h.at), 300).take_while(|&p| p < at) {
            n = (decay(n, t.time, last, 6000) + 1).min(5);
            last = t.time;
        }
        decay(n, at.time, last, 6000) as f64
    }

    pub(super) fn tulay(&self, i: usize, at: Position, on: bool) -> f64 {
        let role = &self.roles[i];
        let Some(start) = role
            .cast(Skill, at, 12000)
            .filter(|c| on && c.time >= self.entered(at))
        else {
            return 0.;
        };
        let hits = role
            .hits
            .iter()
            .filter(|h| h.on && h.kind == Normal && h.at.time >= start.time && h.at < at)
            .map(|h| h.at);
        ((at.time - start.time).seconds().floor() + 2. * spaced(hits, 300).count() as f64).min(10.)
    }

    pub(super) fn surfs(&self, i: usize, at: Position) -> f64 {
        let role = &self.roles[i];
        let Some(start) = spaced(role.casts(Skill), 15000).find(|&p| within(p, at, 14000)) else {
            return 0.;
        };
        let hits = role
            .hits
            .iter()
            .filter(|h| h.on && h.kind == Normal && h.at > start && h.at < at)
            .map(|h| h.at);
        4usize.saturating_sub(spaced(hits, 1500).count()) as f64
    }

    pub(super) fn notions(&self, i: usize, at: Position, plunge: bool) -> f64 {
        let role = &self.roles[i];
        flag(role.commands.iter().any(|&(p, k)| {
            (if plunge {
                k == Plunge
            } else {
                matches!(k, Skill | Burst)
            }) && within(p, at, 15000)
                && !role.hits.iter().any(|h| {
                    h.on && h.kind == Plunge && h.at > p && h.at.time + Time::ms(100) <= at.time
                })
        }))
    }

    pub(super) fn favor(&self, i: usize, at: Position) -> bool {
        self.roles[i].hit(Skill, at, 6000)
            || self.roles[i].lunar.iter().any(|&p| within(p, at, 6000))
    }

    pub(super) fn boosted(&self, at: Position) -> bool {
        self.reactions.iter().any(|h| {
            h.kind == Reaction::Frozen
                && within(h.at, at, 5000)
                && self.roles[h.actor]
                    .hits(Skill)
                    .any(|p| p.root == h.at.root && p.time == h.at.time)
        })
    }

    pub(super) fn twilight(&self, i: usize, at: Position) -> f64 {
        (spaced(
            self.roles[i]
                .hits
                .iter()
                .filter(|h| h.at < at && h.at.time >= Time::ms(7000))
                .map(|h| h.at),
            7000,
        )
        .count()
            % 3) as f64
    }

    pub(super) fn disaster(&self, i: usize, at: Position) -> (f64, f64) {
        let role = &self.roles[i];
        let Some(start) = spaced(role.casts(Skill), 18000).find(|&p| within(p, at, 17000)) else {
            return (0., 0.);
        };
        if self
            .switches
            .iter()
            .any(|s| s.from == i && start < s.at && s.at < at)
        {
            return (0., 0.);
        }
        let mut attack = start.time + Time::ms(3000);
        let mut skill = attack;
        let mut ready = start.time;
        for h in role.hits.iter().filter(|h| h.at > start && h.at < at) {
            if h.at.time < ready {
                continue;
            }
            match h.kind {
                Normal | Charged => attack = attack + Time::ms(1000),
                Skill | Burst => skill = skill + Time::ms(1000),
                _ => continue,
            }
            ready = h.at.time + Time::ms(100);
        }
        (flag(at.time < skill), flag(at.time < attack))
    }

    pub(super) fn silverdawn(&self, i: usize, at: Position) -> bool {
        let role = &self.roles[i];
        let Some(start) = role
            .commands
            .iter()
            .rev()
            .find(|(p, k)| *p < at && matches!(k, Skill | Burst))
            .map(|v| v.0)
        else {
            return false;
        };
        let mut until = start.time + Time::ms(6000);
        for p in spaced(
            role.stars.iter().copied().filter(|&p| start < p && p < at),
            100,
        )
        .take(8)
        {
            if p.time >= until {
                break;
            }
            until = until + Time::ms(3000);
        }
        at.time < until
    }

    pub(super) fn torrents(&self, i: usize, at: Position) -> (bool, bool) {
        let role = &self.roles[i];
        let hits = role
            .hits
            .iter()
            .filter(|h| h.element == Element::Electro)
            .map(|h| (h.at, true));
        let stars = role.stars.iter().map(|&p| (p, false));
        let mut until = Time::default();
        let mut strong = false;
        for (t, electro) in merge(hits, stars).take_while(|(p, _)| *p < at) {
            if electro {
                if t.time >= until {
                    strong = false;
                }
                until = t.time + Time::ms(15000);
            } else if t.time < until {
                strong = true;
            }
        }
        (at.time < until, at.time < until && strong)
    }

    pub(super) fn daybreak(&self, i: usize, at: Position) -> [f64; 3] {
        let mut values = [0u64; 3];
        let mut ready = [Time::default(); 3];
        let mut on = self.first == i;
        let mut entry = Time::default();
        let mut previous = entry;
        let hits = self.roles[i].hits.iter().filter_map(|h| {
            Some((
                h.at,
                Some(match h.kind {
                    Normal => 0,
                    Skill => 1,
                    Burst => 2,
                    _ => return None,
                }),
            ))
        });
        let switches = self
            .switches
            .iter()
            .filter(|s| s.to == i || s.from == i)
            .map(|s| (s.at, None));
        for (p, kind) in merge(switches, hits)
            .take_while(|(p, _)| *p < at)
            .chain(std::iter::once((at, None)))
        {
            if on {
                let elapsed = (p.time - entry).ticks() / 3000 - (previous - entry).ticks() / 3000;
                for n in &mut values {
                    *n = n.saturating_sub(elapsed);
                }
            } else if p.time >= entry + Time::ms(3000) {
                values = [6; 3];
            }
            if let Some(j) = kind {
                if p.time >= ready[j] {
                    values[j] = (values[j] + 1).min(6);
                    ready[j] = p.time + Time::ms(100);
                }
            } else {
                on = !on;
                entry = p.time;
            }
            previous = p.time;
        }
        values.map(|n| n as f64)
    }
}
