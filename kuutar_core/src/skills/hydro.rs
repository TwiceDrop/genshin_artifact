use super::*;

pub(super) fn passives(s: &State<'_>, p: &mut Panel) {
    let c = s.c;
    let f = &s.params;
    let co = c.constellation;
    let mut add = |key, v| p.add(&c.name, key, v);
    match c.name.as_str() {
        "Candace" if co >= 2 => add(HPPercentage, 0.2 * f.n("c2_rate")),
        "SangonomiyaKokomi" => {
            add(HealingBonus, 0.25);
            add(CriticalRate, -1.);
        }
        "Xingqiu" if c.talent2() => add(HydroBonus, 0.2),
        "Neuvillette" if c.talent2() => add(
            HydroBonus,
            ((f.n("current_hp") - 30.) * 0.006).clamp(0., 0.3),
        ),
        "Nilou" if c.talent1() => add(ElementalMastery, 100. * f.n("golden_rate")),
        "Yelan" => add(
            HPPercentage,
            [0., 0.06, 0.12, 0.18, 0.30][f.n("team_element_count") as usize],
        ),
        _ => (),
    }
}

pub(super) fn conversion(s: &State<'_>, conv: &mut Conversion) {
    let c = s.c;
    match c.name.as_str() {
        "Nilou" => {
            if c.constellation >= 6 {
                conv.add(CriticalRate, Scale::from(HP, 0.006).thousands().cap(0.3));
                conv.add(CriticalDamage, Scale::from(HP, 0.012).thousands().cap(0.6));
            }
            if c.talent2() {
                let r = s.params.n("golden_rate");
                conv.add(
                    EnhanceBloom,
                    Scale::from(HP, 0.09 * r)
                        .above(30000.)
                        .thousands()
                        .cap(4. * r),
                );
            }
        }
        "Sigewinne" if c.constellation >= 6 => {
            conv.add(
                CriticalElementalBurst,
                Scale::from(HP, 0.004).thousands().cap(0.2),
            );
            conv.add(
                CriticalDamageElementalBurst,
                Scale::from(HP, 0.022).thousands().cap(1.1),
            );
        }
        _ => (),
    }
}

pub(super) fn skill(s: &State<'_>, opt: &Fields<'_>, h: &mut Prepared) {
    let c = s.c;
    let co = c.constellation;
    match c.name.as_str() {
        "Candace" if h.index < 9 => {
            if !opt.flag("crown") {
                h.element = Physical;
            } else if h.index <= 4 {
                h.adj.bonus += 0.2;
                if c.talent2() {
                    h.shifts
                        .push(Shift::Bonus(Scale::from(HP, 0.005).thousands()));
                }
            }
        }
        "KamisatoAyato" => {
            if (9..=11).contains(&h.index) {
                const WAVE: [f64; 15] = [
                    0.0056, 0.0061, 0.0065, 0.0072, 0.0076, 0.0082, 0.0089, 0.0096, 0.0103, 0.0111,
                    0.0119, 0.0127, 0.0134, 0.0142, 0.015,
                ];
                h.shifts.push(Shift::Flat(Scale::from(
                    HP,
                    WAVE[c.skill2] * opt.n("e_stack"),
                )));
            }
            if h.hit.def.category == BonusNormalAttack && opt.flag("in_q") {
                h.adj.bonus += (0.11 + c.skill3 as f64 * 0.01).min(0.2);
            }
        }
        "Mualani" => {
            if h.index == 7 {
                if co >= 4 {
                    h.adj.bonus += 0.75;
                }
                if c.talent2() {
                    h.hp += 0.15 * s.params.n("talent2_stack");
                }
            }
            if h.index == 8 && co >= 1 {
                h.hp += 0.66;
            }
        }
        "Neuvillette" if h.index == 4 => {
            let stacks = opt.n("talent1_stack") as usize;
            h.hp *= [1., 1.1, 1.25, 1.6][stacks];
            if co >= 2 {
                h.adj.critical_damage += 0.14 * stacks as f64;
            }
        }
        "Nilou" if co >= 1 && h.index == 13 => h.adj.bonus += 0.65,
        "SangonomiyaKokomi" if h.index <= 3 || h.index == 8 => {
            if !opt.flag("after_q") {
                h.hp = 0.;
            } else if h.index <= 3 && c.talent2() {
                h.shifts.push(Shift::HealingToHp);
            }
        }
        "Xingqiu" if co >= 4 && matches!(h.index, 15 | 16) && opt.flag("c4") => {
            h.hit.def.atk *= 1.5
        }
        _ => (),
    }
}
