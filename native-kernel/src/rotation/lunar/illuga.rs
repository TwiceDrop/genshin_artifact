use super::{app, Attack, Plan};
use crate::timeline::{Element, Position, Time};
use serde_json::json;

#[derive(Default)]
pub(super) struct Illuga {
    pub role: usize,
    used: usize,
    capacity: usize,
    until: Time,
    window: Option<usize>,
}

impl Illuga {
    pub fn new(role: usize) -> Self {
        Self {
            role,
            ..Self::default()
        }
    }
    pub fn reaction(&mut self, t: Time) {
        if t < self.until && self.used < self.capacity {
            self.capacity = 36;
        }
    }
    pub fn before(&mut self, p: &mut Plan<'_>, active: usize, h: &mut Attack) {
        let s = &mut h.data;
        if s.role == self.role {
            s.params = json!({"Illuga":{"q_buff_active":false,"p2_buff_active":false,"full_moon":false,"team_hydro_geo_count":1}});
        }
        if s.element != Element::Geo || s.role != active || s.at.time >= self.until {
            return;
        }
        let before = self.used;
        for _ in &h.targets {
            let spent = self.used < self.capacity;
            s.quills.push(spent);
            self.used += usize::from(spent);
        }
        if self.used == self.capacity {
            if let Some(i) = self.window.take() {
                p.windows[i].close_after(s.at);
            }
        }
        if p.rotation.characters[self.role].constellation < 2 {
            return;
        }
        for index in 0..self.used / 7 - before / 7 {
            let origin = p.roots.iter().find(|r| r.id() == s.action).unwrap();
            let at = Position {
                time: s.at.time + Time::frames(50),
                step: 0,
                ..s.at
            };
            let mut hit = Attack::new(
                origin,
                format!("{}/illuga-c2/{index}", s.part),
                Time::default(),
                11,
                "burst",
                Element::Geo,
            )
            .attachment(app(1.0))
            .at(at);
            hit.data.role = self.role;
            hit.targets = vec![0];
            p.hit(hit);
        }
    }
    pub fn hit(&mut self, p: &mut Plan<'_>, h: &Attack, cages: bool) {
        let s = &h.data;
        if s.index == 10 {
            self.used = 0;
            self.capacity = if cages { 36 } else { 21 };
            self.until = s.at.time + Time::ms(20000);
            self.window = Some(p.window(
                self.role,
                "夜莺之歌",
                Position {
                    step: s.at.step + 1,
                    ..s.at
                },
                Time::ms(20000),
            ));
        }
        if matches!(s.index, 8..=10) && p.rotation.characters[self.role].talent1() {
            p.window(
                self.role,
                "执灯之誓",
                Position {
                    step: s.at.step + 1,
                    ..s.at
                },
                Time::ms(20000),
            );
        }
    }
}
