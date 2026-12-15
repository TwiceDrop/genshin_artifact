use super::*;

// Coil and Rushing Ice amounts are independently rounded in the talent data.
const COIL: [[f64; 15]; 4] = [
    [
        0.0585, 0.062, 0.0655, 0.07, 0.0735, 0.077, 0.0816, 0.0861, 0.0907, 0.0952, 0.0998, 0.1043,
        0.1089, 0.1134, 0.118,
    ],
    [
        0.1169, 0.1239, 0.1309, 0.14, 0.147, 0.154, 0.1631, 0.1722, 0.1813, 0.1904, 0.1995, 0.2086,
        0.2177, 0.2268, 0.2359,
    ],
    [
        0.1754, 0.1859, 0.1964, 0.21, 0.2205, 0.231, 0.2447, 0.2583, 0.272, 0.2856, 0.2993, 0.3129,
        0.3266, 0.3402, 0.3539,
    ],
    [
        0.2923, 0.3098, 0.3273, 0.35, 0.3675, 0.385, 0.4078, 0.4305, 0.4533, 0.476, 0.4988, 0.5215,
        0.5443, 0.567, 0.5898,
    ],
];
const LIGHTFALL: [f64; 15] = [
    0.7499, 0.811, 0.872, 0.9592, 1.0202, 1.09, 1.1859, 1.2818, 1.3778, 1.4824, 1.6023, 1.7433,
    1.8843, 2.0253, 2.1791,
];

pub(super) fn passives(s: &State<'_>, p: &mut Panel) {
    let c = s.c;
    let f = &s.params;
    let co = c.constellation;
    // The legacy solo C4 snapshots Layla before weapon passives and artifacts.
    if c.name == "Layla" && co >= 4 && f.flag("c4_enabled") {
        let flat = p[HPBase] * (1. + p[HPPercentage]) * 0.05;
        p.add("Layla.C4", ExtraDmgNormalAttack, flat);
        p.add("Layla.C4", ExtraDmgChargedAttack, flat);
    }
    let mut add = |stat, amount| p.add(&c.name, stat, amount);
    match c.name.as_str() {
        "Charlotte" => {
            add(HealingBonus, 0.05 * f.n("talent2_fontaine_count"));
            add(CryoBonus, 0.05 * f.n("talent2_non_fontaine_count"));
            if co >= 2 {
                add(ATKPercentage, 0.1 * f.n("c2_count") * f.n("c2_rate"));
            }
        }
        "Freminet" => {
            if co >= 4 {
                add(ATKPercentage, 0.09 * f.n("c4_stack"));
            }
            if co >= 6 {
                add(CriticalDamage, 0.12 * f.n("c6_stack"));
            }
        }
        "Rosaria" if c.talent1() && f.flag("e_from_behind") => add(CriticalRate, 0.12),
        "Ganyu" if c.talent2() => add(CryoBonus, 0.2 * f.n("talent2_rate")),
        "Lohen" if f.flag("talent_atk_buff_active") => add(ATKPercentage, 0.15),
        "KamisatoAyaka" => {
            if c.talent1() {
                add(BonusNormalAttack, 0.30 * f.n("talent1_rate"));
                add(BonusChargedAttack, 0.30 * f.n("talent1_rate"));
            }
            if c.talent2() {
                add(CryoBonus, 0.18 * f.n("talent2_rate"));
            }
        }
        _ => (),
    }
}

pub(super) fn skill(s: &State<'_>, opt: &Fields<'_>, h: &mut Prepared) {
    let c = s.c;
    let co = c.constellation;
    let f = &s.params;
    match c.name.as_str() {
        "Aloy" if h.index <= 4 => {
            let coils = opt.n("coil_count") as usize;
            if coils < 4 {
                h.element = Physical;
            }
            if coils > 0 {
                h.adj.bonus += COIL[coils - 1][c.skill2];
            }
        }
        "Eula" if h.index == 17 => h.hit.def.atk += LIGHTFALL[c.skill3] * opt.n("lightfall_stack"),
        "Freminet" if (11..=18).contains(&h.index) => {
            if co >= 1 {
                h.adj.critical_rate += 0.15;
            }
            if c.talent2() {
                h.adj.bonus += 0.4 * opt.n("talent2_rate");
            }
        }
        "Ganyu" if matches!(h.index, 8 | 9) && c.talent1() => {
            h.adj.critical_rate += 0.2 * opt.n("talent1_rate")
        }
        "KamisatoAyaka" => {
            if h.index <= 10 && !opt.flag("after_dash") {
                h.element = Physical;
            }
            if co >= 6 && matches!(h.index, 6 | 7) && opt.flag("use_c6") {
                h.adj.bonus += 2.98;
            }
        }
        "Layla" => {
            if c.talent2() && h.index == 9 {
                h.hp += 0.015;
            }
            if co >= 6 && matches!(h.index, 9 | 10) {
                h.adj.bonus += 0.4;
            }
        }
        "Lohen" => {
            if f.flag("arcane_active") && matches!(h.index,0..=6|10..=16) {
                h.adj.bonus += 0.4;
            }
            if matches!(h.index, 20 | 21) {
                let count = f.n("vie_count").min(if co >= 1 { 300. } else { 100. });
                h.adj.bonus += 0.004 * count;
                if co >= 6 && f.flag("c6_buff_active") {
                    h.adj.critical_damage += 1.75;
                }
            }
        }
        _ => (),
    }
}
