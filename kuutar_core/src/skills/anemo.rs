use super::*;

fn infusion(f: &Fields<'_>) -> Element {
    [Anemo, Pyro, Hydro, Electro, Cryo][f.n("infused_element") as usize]
}

pub(super) fn passives(s: &State<'_>, p: &mut Panel) {
    let c = s.c;
    let co = c.constellation;
    let f = &s.params;
    let mut add = |k, v| p.add(&c.name, k, v);
    match c.name.as_str() {
        "Jahoda" => {
            if f.flag("p3_active") {
                add(ElementalMastery, 100.);
            }
            if co >= 6 && f.flag("c6_active") {
                add(CriticalRate, 0.05);
                add(CriticalDamage, 0.4);
            }
        }
        "Lynette" => {
            if c.talent1() {
                add(
                    ATKPercentage,
                    0.04 * (1. + f.n("talent1_count")) * f.n("talent1_rate"),
                );
            }
            if c.talent2() {
                add(BonusElementalBurst, 0.15 * f.n("talent2_rate"));
            }
        }
        "Prune" => {
            if f.flag("arcane_atk_active") {
                add(ATKPercentage, 0.6);
                if f.flag("arcane_swirl_atk_active") {
                    add(ATKPercentage, 0.3);
                }
            }
            if co >= 2 {
                if f.flag("c2_hunt_active") {
                    add(ATKPercentage, 0.1);
                }
                add(ATKPercentage, 0.05 * f.n("c2_hit_stack"));
            }
            if co >= 6 && f.flag("c6_buff_active") {
                add(ATKFixed, 350.);
            }
        }
        "Varka" if co >= 4 && f.flag("c4_bonus") => {
            add(AnemoBonus, 0.2);
            let elem = infusion(f);
            if elem != Anemo {
                add(elements(elem).0, 0.2);
            }
        }
        "Venti" => {
            add(BonusBase, 0.5 * f.n("song_of_time_rate"));
            if co >= 6 && f.flag("c6_crit_dmg") {
                add(CriticalDamage, 1.);
            }
        }
        "Xianyun" => {
            let stacks = f.n("talent1_stack");
            add(
                CriticalPlungingAttack,
                if stacks <= 1. {
                    0.04 * stacks
                } else {
                    0.02 * (1. + stacks)
                },
            );
            if co >= 2 && f.n("butianti_count") > 0. {
                add(ATKPercentage, 0.2);
            }
        }
        _ => (),
    }
}

pub(super) fn conversion(s: &State<'_>, conv: &mut Conversion) {
    let f = &s.params;
    match s.c.name.as_str() {
        "Prune" if f.flag("a4_active") => {
            conv.add(BonusBase, Scale::from(ATK, 0.00025).above(2000.).cap(0.5))
        }
        "Varka" if infusion(f) != Anemo => {
            for stat in [AnemoBonus, elements(infusion(f)).0] {
                conv.add(stat, Scale::from(ATK, 0.0001).cap(0.25));
            }
        }
        _ => (),
    }
}

pub(super) fn skill(s: &State<'_>, opt: &Fields<'_>, h: &mut Prepared) {
    let c = s.c;
    let co = c.constellation;
    let f = &s.params;
    let i = h.index;
    match c.name.as_str() {
        "Chasca" if (11..=15).contains(&i) => {
            if i >= 12 && c.talent1() {
                let count = f.n("element_count").max(opt.n("element_count"));
                h.adj.bonus += [0., 0.15, 0.35, 0.65][count as usize];
            }
            if co >= 6 {
                h.adj.critical_damage += 1.2 * f.n("c6_rate").max(opt.n("c6_rate"));
            }
        }
        "Jahoda" => {
            if matches!(i, 11 | 13) {
                if f.flag("p2_pyro") {
                    h.element = Pyro;
                    if i == 13 {
                        h.hit.def.atk *= 1.3;
                    }
                } else if f.flag("p2_hydro") {
                    h.element = Hydro;
                }
            }
            if i >= 14 && f.flag("p2_hydro") {
                h.amount = 1.2;
            }
        }
        "KaedeharaKazuha" if co >= 6 && opt.flag("after_e_or_q") && i <= 17 => {
            if i <= 10 {
                h.element = Anemo;
            }
            h.shifts
                .push(Shift::Bonus(Scale::from(ReactionMastery, 0.002)));
        }
        "Lanyan" if c.talent2() => {
            h.hit.def.em += match i {
                8..=12 => 3.09,
                14 => 7.74,
                _ => 0.,
            }
        }
        "Sayu" if co >= 6 => match i {
            23 => h.shifts.push(Shift::AttackRatio(
                Scale::from(ReactionMastery, 0.002).cap(4.),
            )),
            24 => h
                .shifts
                .push(Shift::Flat(Scale::from(ReactionMastery, 3.).cap(6000.))),
            _ => (),
        },
        "ShikanoinHeizou" if co >= 6 && (13..=16).contains(&i) => {
            h.adj.critical_rate += 0.04 * (i - 12) as f64;
            if i == 16 {
                h.adj.critical_damage += 0.32;
            }
        }
        "Varka" => {
            if i <= 10 || (15..=29).contains(&i) {
                h.adj.bonus += 0.075 * f.n("swirl_stacks");
                if co >= 6 {
                    h.adj.critical_damage += 0.2 * f.n("swirl_stacks");
                }
            }
            if (15..=29).contains(&i) {
                let stance = [0., 0.4, 1.2][f.n("p2_config") as usize];
                let first = if co >= 1 && i >= 26 {
                    f.n("c1_rate")
                } else {
                    0.
                };
                h.hit.def.atk *= 1. + stance * f.n("p2_rate") + first;
            }
            if matches!(i, 15 | 17 | 19 | 20 | 22 | 24 | 26 | 28 | 30) {
                h.element = infusion(f);
            }
        }
        "Venti" if co >= 2 && i == 15 && opt.flag("wind_active") => h.hit.def.atk *= 3.,
        "Venti" if i == 17 => h.hit.def.atk *= 1. + 0.35 * f.n("song_of_time_rate"),
        "Venti" if co >= 1 && i == 22 => h.hit.def.atk *= 1.4,
        "Wanderer" => {
            if co >= 1 && i == 7 {
                h.hit.def.atk = 0.5;
            }
            if co >= 2 && i == 12 && opt.flag("e_enabled") {
                let maximum = if opt.flag("e_hydro") { 120. } else { 100. };
                h.adj.bonus += ((maximum - opt.n("sdpoints")) * 0.04).clamp(0., 2.);
            }
        }
        "Xianyun" => {
            if matches!(i, 7 | 8 | 10..=12) {
                let factor = if co >= 2 { 2. } else { 1. };
                h.shifts.push(Shift::Flat(
                    Scale::from(ATK, 2. * factor * f.n("talent2_rate")).cap(9000. * factor),
                ));
            }
            if co >= 6 && (10..=12).contains(&i) {
                h.adj.critical_damage += [0., 0.15, 0.35, 0.7][f.n("butianti_count") as usize];
            }
        }
        "Xiao" => {
            const MASK: [f64; 15] = [
                0.5845, 0.6195, 0.6545, 0.7, 0.735, 0.77, 0.8155, 0.861, 0.9065, 0.952, 0.9975,
                1.043, 1.0885, 1.134, 1.1795,
            ];
            if opt.flag("after_q") {
                if i < 14 {
                    h.adj.bonus += MASK[c.skill3];
                }
                if c.talent1() {
                    h.adj.bonus += 0.05 * (1. + opt.n("talent1_stack"));
                }
            } else if i < 14 {
                h.element = Physical;
            }
            if c.talent2() && i == 14 {
                h.adj.bonus += 0.15 * opt.n("talent2_stack");
            }
        }
        _ => (),
    }
}
