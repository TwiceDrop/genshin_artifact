use super::*;

pub(super) fn passives(s: &State<'_>, p: &mut Panel) {
    let c = s.c;
    let co = c.constellation;
    let f = &s.params;
    let mut add = |k, v| p.add(&c.name, k, v);
    match c.name.as_str() {
        "Arlecchino" => {
            add(PyroBonus, 0.4);
            if co >= 6 {
                for stat in [CriticalNormalAttack, CriticalElementalBurst] {
                    add(stat, 0.1 * f.n("c6_ratio"));
                }
                for stat in [CriticalDamageNormalAttack, CriticalDamageElementalBurst] {
                    add(stat, 0.7 * f.n("c6_ratio"));
                }
            }
        }
        "Chevreuse" => {
            for stat in [ResMinusElectro, ResMinusPyro] {
                add(stat, 0.4 * f.n("talent1_rate"));
            }
            if co >= 6 {
                for stat in [ElectroBonus, PyroBonus] {
                    add(stat, 0.2 * f.n("c6_stack"));
                }
            }
        }
        "Dehya" if co >= 1 => add(HPPercentage, 0.2),
        "Durin" => {
            let bonus = if f.flag("magical_mystery") { 0.35 } else { 0.2 };
            match f.n("transmutation") as u8 {
                1 => add(ResMinusPyro, bonus),
                2 => {
                    add(EnhanceVaporize, bonus * 2.);
                    add(EnhanceMelt, bonus * 2.);
                }
                _ => (),
            }
            if co >= 2 && f.flag("c2_active") {
                add(PyroBonus, 0.5);
            }
        }
        "Gaming" => {
            if co >= 2 {
                add(ATKPercentage, 0.2 * f.n("c2_rate"));
            }
            if c.talent2() && !f.flag("hp_above50") {
                add(IncomingHealingBonus, 0.2);
            }
        }
        "Lyney" => {
            if co >= 2 {
                add(CriticalDamage, 0.2 * f.n("c2_stack"));
            }
            if co >= 4 {
                add(ResMinusPyro, 0.2 * f.n("c4_rate"));
            }
        }
        "Nicole" => {
            if co >= 2 && f.flag("c2_res_minus_active") {
                add(ResMinusPyro, 0.25);
            }
            if co >= 6 && f.flag("c6_def_ignore_active") {
                add(DefPenetration, 0.4);
            }
        }
        _ => (),
    }
}

pub(super) fn conversion(s: &State<'_>, conv: &mut Conversion) {
    let c = s.c;
    let f = &s.params;
    match c.name.as_str() {
        "Chevreuse" => {
            let r = f.n("talent2_rate");
            conv.add(
                ATKPercentage,
                Scale::from(HP, 0.01 * r).thousands().cap(0.4 * r),
            );
        }
        "Nicole" => {
            // The two fixed grants do not feed back into the E snapshot.
            let flat = if f.flag("ascended_blessing_active") {
                300.
            } else {
                0.
            } + if c.constellation >= 2 && f.flag("c2_extra_atk_active") {
                300.
            } else {
                0.
            };
            if f.flag("divine_blessing_active") {
                let rate = 0.0825
                    + 0.0075 * c.skill2.min(9) as f64
                    + 0.009 * c.skill2.saturating_sub(9) as f64;
                let grant = Scale::from(ATK, rate).cap(4000. * rate);
                conv.add(NicoleGrant, grant.clone());
                conv.add(ATKFromSecondaryConversion, grant);
            }
            conv.add(ATKFixed, Scale::from(ATK, 0.).plus(flat));
            conv.add(NicoleGrant, Scale::from(ATK, 0.).plus(flat));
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
        "Arlecchino" => {
            const MASQUE: [f64; 15] = [
                1.204, 1.302, 1.4, 1.54, 1.638, 1.75, 1.904, 2.058, 2.212, 2.38, 2.548, 2.716,
                2.884, 3.052, 3.22,
            ];
            let bond = opt.n("bond_of_life");
            if bond >= 0.3 && i <= 10 {
                h.element = Pyro;
                if i <= 5 {
                    h.hit.def.atk += bond * (MASQUE[c.skill1] + if co >= 1 { 1. } else { 0. });
                }
            }
            if i == 14 && co >= 6 {
                h.hit.def.atk += 7. * bond;
            }
            if i == 15 {
                h.hp += 1.5 * bond;
            }
        }
        "Dehya" => {
            if co >= 1 {
                h.hp += match i {
                    9..=11 => 0.036,
                    12 | 13 => 0.06,
                    _ => 0.,
                };
            }
            if co >= 2 && i == 11 {
                h.adj.bonus += 0.5 * opt.n("c2_rate");
            }
            if co >= 6 && i >= 12 {
                h.adj.critical_rate += 0.1;
                h.adj.critical_damage += 0.15 * opt.n("c6_stack");
            }
        }
        "Diluc" => {
            if opt.flag("pyro") {
                if c.talent2() {
                    h.adj.bonus += 0.2;
                }
            } else if i <= 8 {
                h.element = Physical;
            }
        }
        "Durin" => {
            let form = f.n("transmutation") as u8;
            if i >= 19 {
                let r = h.hit.def.atk * f.n("auspice_smelting");
                h.shifts.push(Shift::AttackRatio(
                    Scale::from(ATK, 0.0003 * r).cap(0.75 * r),
                ));
            }
            if co >= 1 {
                let ratio = match form {
                    1 => 0.6,
                    2 if i >= 13 => 1.5,
                    _ => 0.,
                };
                h.shifts
                    .push(Shift::Flat(Scale::from(ATK, ratio * f.n("c1_ratio"))));
            }
            if i >= 13 {
                if co >= 4 && f.flag("c4_active") {
                    h.adj.bonus += 0.4;
                }
                if co >= 6 && f.flag("c6_active") {
                    h.adj.def_penetration += if form == 2 { 0.7 } else { 0.3 };
                }
            }
        }
        "HuTao" => {
            const STANCE: [f64; 15] = [
                0.0384, 0.0407, 0.043, 0.046, 0.0483, 0.0506, 0.0536, 0.0566, 0.0596, 0.0626,
                0.0656, 0.0685, 0.0715, 0.0745, 0.0775,
            ];
            if opt.flag("after_e") {
                if i <= 10 {
                    h.element = Pyro;
                }
                h.shifts.push(Shift::CappedHpToAtk {
                    ratio: STANCE[c.skill2],
                    base_cap: 4.,
                });
            }
            if co >= 2 && i == 11 {
                h.hp += 0.1;
            }
        }
        "Gaming" if i < 11 => {
            if i <= 8 && opt.flag("pyro") {
                h.element = Pyro;
            }
            if c.talent2() && f.flag("hp_above50") {
                h.adj.bonus += 0.2;
            }
            if co >= 6 {
                h.adj.critical_rate += 0.2;
                h.adj.critical_damage += 0.4;
            }
        }
        "Klee" => {
            if i == 4 {
                h.adj.bonus += 0.5;
                h.hit.def.atk *= [1., 1.15, 1.3, 1.5][opt.n("magus_medal") as usize];
            }
            if i == 11 && co >= 4 && opt.flag("c4_on_field") {
                h.adj.bonus += 1.;
            }
        }
        "Lyney" => {
            const PROP: [f64; 15] = [
                0.532, 0.5719, 0.6118, 0.665, 0.7049, 0.7448, 0.798, 0.8512, 0.9044, 0.9576,
                1.0108, 1.064, 1.1305, 1.197, 1.2635,
            ];
            if i == 10 && c.talent1() {
                h.hit.def.atk += 0.8;
            }
            if i == 12 {
                h.hit.def.atk += PROP[c.skill2] * opt.n("prop_stack");
            }
            if c.talent2() && opt.flag("under_pyro") {
                h.adj.bonus += (0.6 + 0.2 * opt.n("pyro_count")).min(1.);
            }
        }
        "Nicole" => {
            if i == 10 && f.flag("magus_arcane_active") {
                h.hit.def.atk += 3.;
            }
            if co >= 4 && i <= 9 && i != 8 {
                let local = opt.n("c4_atk_buff_ratio");
                let rate = if local > 0. {
                    local
                } else {
                    f.n("c4_atk_buff_ratio")
                };
                h.hit.def.atk += 0.7 * rate;
            }
        }
        "Thoma" if c.talent2() && i == 11 => h.hp += 0.022,
        "Xinyan" if h.element == Physical => {
            let r = opt.n("shield_rate");
            if c.talent2() {
                h.adj.bonus += 0.15 * r;
            }
            if co >= 4 {
                h.adj.res_minus += 0.15 * r;
            }
            if co >= 6 && matches!(i, 4 | 5) {
                h.def += h.hit.def.atk * 0.5;
            }
        }
        "Yanfei" if (3..=8).contains(&i) && opt.flag("after_q") => {
            const SEAL: [f64; 15] = [
                0.334, 0.354, 0.374, 0.4, 0.42, 0.44, 0.466, 0.492, 0.518, 0.544, 0.57, 0.596,
                0.622, 0.648, 0.674,
            ];
            h.adj.bonus += SEAL[c.skill3];
        }
        _ => (),
    }
}
