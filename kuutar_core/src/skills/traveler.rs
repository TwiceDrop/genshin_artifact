//! The twins share talent rules but keep independent identities and data.
use super::*;

pub(super) fn passives(s: &State<'_>, p: &mut Panel) {
    let c = s.c;
    let co = c.constellation;
    let f = &s.params;
    let mut add = |k, v| p.add(&c.name, k, v);
    match s.element {
        Anemo if co >= 2 => add(Recharge, 0.16),
        Geo if co >= 1 && f.flag("c1_active") => add(CriticalRate, 0.1),
        Dendro => {
            let layers = f.n("p1_stacks");
            if c.talent1() {
                add(ElementalMastery, 6. * layers);
            }
            if co >= 6 && layers > 0. {
                add(DendroBonus, 0.12);
                if let Some(&stat) = [HydroBonus, ElectroBonus, PyroBonus]
                    .get((f.n("burst_transform") as usize).wrapping_sub(1))
                {
                    add(stat, 0.12);
                }
            }
        }
        Pyro => {
            if co >= 1 {
                add(
                    BonusBase,
                    if f.flag("nightsoul_state") {
                        0.15
                    } else {
                        0.06
                    },
                );
            }
            if co >= 4 && f.flag("after_q") {
                add(PyroBonus, 0.2);
            }
            if co >= 6 && f.flag("nightsoul_state") {
                for slot in [
                    CriticalDamageNormalAttack,
                    CriticalDamageChargedAttack,
                    CriticalDamagePlungingAttack,
                ] {
                    add(slot, 0.4);
                }
            }
        }
        Electro => {
            if co >= 2 && f.flag("c2_active") {
                add(ResMinusElectro, 0.15);
            }
        }
        _ => (),
    }
}

pub(super) fn conversion(s: &State<'_>, conv: &mut Conversion) {
    if s.element == Electro && s.params.flag("amulet_active") {
        // Capture the recipient's equipped recharge once, before the pickup.
        let echo = if s.c.talent2() { 0.1 } else { 0. };
        conv.add(Recharge, Scale::from(Recharge, echo).plus(0.2));
    }
}

pub(super) fn skill(s: &State<'_>, h: &mut Prepared) {
    let f = &s.params;
    match s.element {
        Hydro if h.index == 10 && s.c.talent2() => {
            h.adj.flat += (0.45 * f.n("hp_consumed")).min(5000.)
        }
        Hydro if h.index == 11 && !f.flag("suffusion") => h.hp = 0.,
        Dendro if s.c.talent2() && h.index >= 10 => {
            h.shifts.push(Shift::Bonus(Scale::from(
                ElementalMastery,
                if h.index == 10 { 0.0015 } else { 0.001 },
            )));
        }
        Pyro if matches!(h.index, 5 | 6) && f.flag("foreign_starfire_active") => {
            h.element = Pyro;
            h.shifts.push(Shift::Flat(Scale::from(ATK, 2.)));
        }
        _ => (),
    }
}
