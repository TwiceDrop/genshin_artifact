use super::*;

pub(super) fn passives(s: &State<'_>, p: &mut Panel) {
    let c = s.c;
    let co = c.constellation;
    let f = &s.params;
    let mut add = |k, v| p.add(&c.name, k, v);
    match c.name.as_str() {
        "Alhaitham" => {
            if co >= 2 {
                add(ElementalMastery, 50. * f.n("c2_stack"));
            }
            if co >= 4 {
                add(DendroBonus, 0.1 * f.n("c4_stack"));
            }
            if co >= 6 {
                add(CriticalRate, 0.1 * f.n("c6_rate"));
                add(CriticalDamage, 0.7 * f.n("c6_rate"));
            }
        }
        "Baizhu" if c.talent1() => {
            if f.flag("hp_below_50") {
                add(HealingBonus, 0.2);
            } else {
                add(DendroBonus, 0.25);
            }
        }
        "Collei" if co >= 1 => add(Recharge, 0.2),
        "Kaveh" if c.talent2() => add(ElementalMastery, 25. * f.n("talent2_stack")),
        "Kinich" if co >= 2 => add(ResMinusDendro, 0.3),
        "Nahida" if co >= 4 && f.n("c4_e_count") > 0. => {
            add(ElementalMastery, 80. + 20. * f.n("c4_e_count"))
        }
        "Tighnari" => {
            if c.talent1() {
                add(ElementalMastery, 50. * f.n("talent1_ratio"));
            }
            if co >= 1 {
                add(CriticalChargedAttack, 0.15);
            }
            if co >= 2 {
                add(DendroBonus, 0.2 * f.n("c2_ratio"));
            }
        }
        _ => (),
    }
}

pub(super) fn conversion(s: &State<'_>, conv: &mut Conversion) {
    if s.c.name == "Yaoyao" && s.c.constellation >= 4 {
        let coverage = s.params.n("c4_rate");
        conv.add(
            ElementalMastery,
            Scale::from(HP, 0.003 * coverage).cap(120. * coverage),
        );
    }
}

pub(super) fn skill(s: &State<'_>, opt: &Fields<'_>, h: &mut Prepared) {
    let c = s.c;
    let co = c.constellation;
    let i = h.index;
    match c.name.as_str() {
        "Alhaitham" => {
            if i <= 10 && !opt.flag("under_e") {
                h.element = Physical;
            }
            if i >= 12 && c.talent2() {
                h.shifts
                    .push(Shift::Bonus(Scale::from(ReactionMastery, 0.001).cap(1.)));
            }
        }
        "Baizhu" if co >= 6 && i == 12 => h.hp += 0.08,
        "Emilie" => {
            if i <= 4 && co >= 6 && opt.flag("use_c6") {
                h.element = Dendro;
                h.hit.def.atk += 3.;
            }
            if co >= 1 && i == 13 {
                h.adj.bonus += 0.2;
            }
            if co >= 2 && h.element == Dendro && opt.flag("c2_res_minus") {
                h.adj.res_minus += 0.3;
            }
            if c.talent2() && opt.flag("enemy_burn") {
                h.shifts
                    .push(Shift::Bonus(Scale::from(ATK, 0.00015).cap(0.36)));
            }
        }
        "Kaveh" if i <= 8 && opt.flag("after_q") => h.element = Dendro,
        "Kinich" => {
            if (9..=11).contains(&i) {
                if c.talent2() {
                    h.hit.def.atk += 3.2 * opt.n("hunters_exp");
                }
                if co >= 1 {
                    h.adj.critical_damage += 1.;
                }
                if co >= 2 && i >= 10 {
                    h.adj.bonus += 1.;
                }
            }
            if co >= 4 && i >= 12 {
                h.adj.bonus += 0.7;
            }
        }
        "Kirara" if i >= 11 && c.talent2() => {
            let ratio = if i < 14 { 0.004 } else { 0.003 };
            h.shifts
                .push(Shift::Bonus(Scale::from(HP, ratio).thousands()));
        }
        "Nahida" if i == 10 => {
            const PYRO_ONE: [f64; 15] = [
                0.1488, 0.16, 0.1711, 0.186, 0.1972, 0.2083, 0.2232, 0.2381, 0.253, 0.2678, 0.2827,
                0.2976, 0.3162, 0.3348, 0.3534,
            ];
            const PYRO_TWO: [f64; 15] = [
                0.2232, 0.2399, 0.2567, 0.279, 0.2957, 0.3125, 0.3348, 0.3571, 0.3794, 0.4018,
                0.4241, 0.4464, 0.4743, 0.5022, 0.5301,
            ];
            if opt.flag("q_bonus") {
                h.adj.bonus += if opt.n("q_bonus_count") == 1. {
                    PYRO_ONE[c.skill3]
                } else {
                    PYRO_TWO[c.skill3]
                };
            }
            if c.talent2() {
                h.shifts.push(Shift::Bonus(
                    Scale::from(ReactionMastery, 0.001).above(200.).cap(0.8),
                ));
                h.shifts.push(Shift::Crit(
                    Scale::from(ReactionMastery, 0.0003).above(200.).cap(0.24),
                ));
            }
        }
        "Tighnari"
            if c.talent2()
                && matches!(h.hit.def.category, BonusChargedAttack | BonusElementalBurst) =>
        {
            h.shifts
                .push(Shift::Bonus(Scale::from(ReactionMastery, 0.0006).cap(0.6)));
        }
        _ => (),
    }
}
