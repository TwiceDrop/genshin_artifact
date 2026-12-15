//! Vodyanitsa shares two finite pools across direct hits and each actual
//! contributor to a stellar swirl. Resolve after elemental conversion and
//! delayed bubble/stellar impacts have their final timestamps and targets.
use crate::rotation::{Compiled, Resource, Rotation};
use crate::special::{ImpactKind, SpecialKind};
use crate::timeline::{Element, EventKind};

const FRONT: &str = "vodyanitsa.a4.front";
const BACK: &str = "vodyanitsa.a4.back";

pub(crate) fn resolve(rotation: &Rotation, compiled: &mut Compiled) {
    let Some(owner) = rotation
        .characters
        .iter()
        .position(|c| c.name == "Vodyanitsa" && c.talent2())
    else {
        return;
    };
    let mut left = [0usize; 2];
    for e in &compiled.replay.events {
        if e.role == owner && matches!(&e.kind, EventKind::Command{name} if name == "skill") {
            for (pool, (name, limit)) in [(FRONT, 25), (BACK, 10)].into_iter().enumerate() {
                compiled.resources.push(Resource {
                    role: owner,
                    action: e.action.clone(),
                    resource: name.into(),
                    at: e.at,
                    before: left[pool] as f64,
                    after: limit as f64,
                    reason: "skill".into(),
                    enabled: true,
                });
                left[pool] = limit;
            }
            continue;
        }
        if left == [0, 0] || e.hit_element().is_none() || !compiled.covered("vodyFlat", e.at) {
            continue;
        }
        let wandering = e.special_before.is_some_and(|s| s.wandering_active);
        let mut spend = |role: usize| {
            let pool = usize::from(e.active != role);
            let before = left[pool];
            let used = before.min(e.targets.len());
            if used > 0 {
                left[pool] -= used;
                compiled.resources.push(Resource {
                    role,
                    action: e.action.clone(),
                    resource: [FRONT, BACK][pool].into(),
                    at: e.at,
                    before: before as f64,
                    after: left[pool] as f64,
                    reason: e.id.clone(),
                    enabled: true,
                });
            }
            used
        };
        if let EventKind::Special(SpecialKind::Hit(hit)) = &e.kind {
            if !wandering || hit.kind == ImpactKind::Harmony {
                continue;
            }
            let mut contributors = hit.contributors.clone();
            contributors.sort_by_key(|&role| &rotation.axis.members[role].slot);
            let mut uses = [0; 4];
            for role in contributors {
                uses[role] = spend(role);
            }
            compiled.tearsong.insert(e.id.clone(), uses);
        } else if let Some(s) = compiled.segments.iter_mut().find(|s| {
            s.action == e.action && s.part == e.part && s.at == e.at && s.targets == e.targets
        }) {
            let swirl = s.model.as_deref() == Some("direct.stellarSwirl");
            let ordinary = matches!(s.element, Element::Hydro | Element::Cryo)
                && matches!(
                    s.category.as_str(),
                    "normal" | "charged" | "plunge" | "skill" | "burst"
                );
            if (swirl || ordinary) && wandering == swirl {
                s.state["vodyTargets"] = serde_json::json!(spend(e.role));
            }
        }
    }
    compiled.resources.sort_by_key(|r| r.at);
}
