use super::*;

pub(super) fn passives(s: &State<'_>, p: &mut Panel) {
    let c = s.c;
    let f = &s.params;
    let co = c.constellation;
    let mut add = |k, v| p.add(&c.name, k, v);
    match c.name.as_str() {
        "Clorinde" => {
            if c.talent2() {
                add(CriticalRate, 0.1 * f.n("talent2_stack"));
            }
            if co >= 6 {
                add(CriticalRate, 0.1 * f.n("c6_rate"));
                add(CriticalDamage, 0.7 * f.n("c6_rate"));
            }
        }
        "Fischl" if f.flag("magus") => {
            let coverage = if co >= 6 {
                1. + f.n("coordinated_attack_rate")
            } else {
                1.
            };
            add(ATKPercentage, 0.225 * coverage * f.n("overload_rate"));
            add(
                ElementalMastery,
                90. * coverage * f.n("electro_charged_rate"),
            );
        }
        "Iansan" if c.talent1() => add(ATKPercentage, 0.2 * f.n("talent1_rate")),
        "Keqing" if c.talent2() => {
            let value = 0.15 * f.n("talent2_rate");
            add(CriticalRate, value);
            add(Recharge, value);
        }
        "KukiShinobu" => {
            if c.talent1() && f.flag("hp_le_50") {
                add(HealingBonus, 0.15);
            }
            if co >= 6 && f.flag("use_c6") {
                add(ElementalMastery, 150.);
            }
        }
        "Ororon" if co >= 2 => add(ElectroBonus, 0.08 * (1. + f.n("c2_extra_stacks"))),
        "Razor" => {
            add(Recharge, 0.2 * f.n("e_stack"));
            if c.talent2() {
                add(Recharge, 0.3 * f.n("talent2_ratio"));
            }
            if co >= 1 {
                add(BonusBase, 0.1 * f.n("c1_rate"));
            }
            if co >= 2 {
                add(CriticalRate, 0.1 * f.n("c2_rate"));
            }
            if co >= 4 {
                add(DefMinus, 0.15 * f.n("c4_rate"));
            }
            if co >= 6 && f.flag("magus") && f.flag("c6_buff") {
                add(CriticalRate, 0.1);
                add(CriticalDamage, 0.5);
            }
        }
        "Sethos" if c.talent1() && co >= 2 => add(ElectroBonus, 0.15 * f.n("c2_stack")),
        "Varesa" => {
            if c.talent1() {
                add(
                    ATKRatioPlungingAttack,
                    (if f.flag("passion") { 1.8 } else { 0.5 }) * f.n("talent1_rate"),
                );
            }
            if c.talent2() {
                add(ATKPercentage, 0.35 * f.n("talent2_stack"));
            }
        }
        _ => (),
    }
}

pub(super) fn skill(s: &State<'_>, opt: &Fields<'_>, h: &mut Prepared) {
    let c = s.c;
    let co = c.constellation;
    let i = h.index;
    match c.name.as_str() {
        "Clorinde" => {
            if c.talent1() && matches!(h.hit.def.category, BonusNormalAttack | BonusElementalBurst)
            {
                let ratio = if co >= 2 { 0.3 } else { 0.2 };
                h.shifts.push(Shift::Flat(
                    Scale::from(ATK, ratio * s.params.n("talent1_stack")).cap(ratio * 9000.),
                ));
            }
            if co >= 4 && i == 15 {
                h.adj.bonus += (opt.n("bond_of_life") * 100.).floor().min(100.) * 0.02;
            }
        }
        "Dori" if i <= 8 && opt.flag("c6") => h.element = Electro,
        "Keqing" if i <= 10 && !opt.flag("after_e") => h.element = Physical,
        "KukiShinobu" if matches!(i, 11 | 12) => {
            h.shifts.push(Shift::Flat(Scale::from(
                ReactionMastery,
                if i == 11 { 0.75 } else { 0.25 },
            )));
        }
        "Ororon" if i >= 11 => {
            if co >= 1 && c.talent2() && opt.flag("c1_nightming") {
                h.adj.bonus += 0.5;
            }
            if i == 12 {
                h.adj.final_bonus += 1.;
            }
        }
        "RaidenShogun" if i >= 12 => {
            const SLASH: [f64; 15] = [
                0.0389, 0.0418, 0.0447, 0.0486, 0.0515, 0.0544, 0.0583, 0.0622, 0.0661, 0.07,
                0.0739, 0.0778, 0.0826, 0.0875, 0.0923,
            ];
            const SWORD: [f64; 15] = [
                0.0073, 0.0078, 0.0084, 0.0091, 0.0096, 0.0102, 0.0109, 0.0116, 0.0123, 0.0131,
                0.0138, 0.0145, 0.0154, 0.0163, 0.0172,
            ];
            let resolve = if i == 12 {
                SLASH[c.skill3]
            } else {
                SWORD[c.skill3]
            };
            h.hit.def.atk += opt.n("resolve_stack") * resolve;
            if opt.flag("under_e") {
                h.adj.bonus += 90. * (0.0022 + 0.0001 * c.skill2.min(8) as f64);
            }
            if co >= 2 {
                h.adj.def_penetration += 0.6;
            }
        }
        "Sethos" if i == 8 && c.talent2() => h.hit.def.em += 7.,
        "Varesa" => {
            if co >= 6 && matches!(i, 5 | 6 | 12 | 13 | 16..=18) {
                h.adj.critical_rate += 0.1;
                h.adj.critical_damage += 1.;
            }
        }
        _ => (),
    }
}
