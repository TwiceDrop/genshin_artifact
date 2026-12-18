//! Geo skills that share ATK and DEF scalings or change element during a stance.
use super::*;

pub(super) fn passives(s: &State<'_>, p: &mut Panel) {
    let c = s.c;
    let f = &s.params;
    let mut add = |k, v| p.add(&c.name, k, v);
    match c.name.as_str() {
        "Albedo" if c.constellation >= 1 && f.flag("c1") && f.flag("magus") => {
            add(DEFPercentage, 0.5)
        }
        "Chiori" if c.talent2() && f.flag("talent2") => add(GeoBonus, 0.2),
        "Kachina" if c.talent1() => add(GeoBonus, 0.2 * f.n("talent1_rate")),
        "Navia" if c.talent2() => add(ATKPercentage, 0.2 * f.n("talent2_character_count")),
        "Ningguang" if c.talent2() => add(GeoBonus, 0.12 * f.n("talent2_rate")),
        "Xilonen" => {
            let converted = [
                "sampler_cryo",
                "sampler_pyro",
                "sampler_hydro",
                "sampler_electro",
            ]
            .iter()
            .filter(|k| f.flag(k))
            .count();
            if converted < 2 {
                add(BonusNormalAttack, 0.3 * f.n("talent1_rate"));
            }
            add(DEFPercentage, 0.2 * f.n("talent2_rate"));
        }
        "Zhongli" if c.talent1() => add(ShieldStrength, 0.05 * f.n("talent1_stack")),
        _ => (),
    }
}

// Both stances use the same talent progression. DEF grants ATK only to the
// eligible hits. It must not modify a snapshot or the out-of-stance panel.
const SWEEP: [f64; 15] = [
    0.4, 0.43, 0.46, 0.5, 0.53, 0.56, 0.6, 0.64, 0.68, 0.72, 0.76, 0.8, 0.85, 0.9, 0.95,
];

pub(super) fn skill(s: &State<'_>, opt: &Fields<'_>, h: &mut Prepared) {
    let c = s.c;
    let co = c.constellation;
    let i = h.index;
    match c.name.as_str() {
        "Albedo" => albedo(s, h),
        "AratakiItto" => {
            if opt.flag("after_q") {
                h.def += h.hit.def.atk * SWEEP[c.skill3] * 1.44;
            } else if i < 10 {
                h.element = Physical;
            }
            if c.talent2() && matches!(i, 4 | 5) {
                h.def += 0.35;
            }
            if co >= 6 && (4..=6).contains(&i) {
                h.adj.critical_damage += 0.7;
            }
        }
        "Chiori" if co >= 6 && i <= 5 => h.def += 2.35,
        "Gorou" if c.talent2() => {
            h.def += match i {
                9 => 1.56,
                10 | 11 => 0.156,
                _ => 0.,
            }
        }
        "Kachina" if c.talent2() && matches!(i, 9 | 10) => h.def += 0.2,
        "Navia" => {
            if opt.flag("after_e") && i <= 8 {
                h.element = Geo;
                h.adj.bonus += 0.4;
            }
            if matches!(i, 9 | 10) {
                let shards = opt.n("shard_count");
                let extra = (shards - 3.).max(0.);
                h.adj.bonus += 0.15 * extra;
                if co >= 2 {
                    h.adj.critical_rate += 0.12 * shards.min(3.);
                }
                if co >= 6 {
                    h.adj.critical_damage += 0.45 * extra;
                }
            }
        }
        "Noelle" if i <= 8 || matches!(i, 11 | 12) => {
            if opt.flag("after_q") {
                h.def += h.hit.def.atk * (SWEEP[c.skill3] + if co >= 6 { 0.5 } else { 0. });
            } else if i <= 8 {
                h.element = Physical;
            }
        }
        "Xilonen" if opt.flag("nightsoul") && (4..=10).contains(&i) => {
            h.element = Geo;
            if co >= 6 {
                h.def += 3.;
            }
        }
        "Zhongli" => {
            if i == 13 {
                h.amount = 1.5;
            }
            if c.talent2() {
                h.hp += match i {
                    0..=9 => 0.0139,
                    10..=12 => 0.019,
                    14 => 0.33,
                    _ => 0.,
                };
            }
        }
        _ => (),
    }
}

fn albedo(s: &State<'_>, h: &mut Prepared) {
    let f = &s.params;
    let co = s.c.constellation;
    let magus = f.flag("magus");
    let factor = if magus { 2. } else { 1. };
    for (rate, ratio, cap) in [
        ("isotoma_team_rate", 0.00004, 0.12),
        ("fumo_team_rate", 0.0001, 0.3),
    ] {
        let coverage = f.n(rate);
        if coverage > 0. {
            h.shifts.push(Shift::Bonus(
                Scale::from(DEF, ratio * coverage).cap(cap * coverage),
            ));
        }
    }
    if matches!(h.index, 10 | 11) && magus {
        let chalk = f.n("chalk_rate");
        if f.flag("own_fumo") {
            h.def += 2.4 * chalk;
        }
        if f.flag("enemy_le_50") {
            h.adj.bonus += 0.25 * chalk;
        }
    }
    if co >= 2 && matches!(h.index, 12 | 13) {
        h.def += 0.3 * f.n("fatal_count");
    }
    if co >= 2 && h.index == 14 {
        h.def += 3.;
    }
    if co >= 4 && h.hit.def.category == BonusPlungingAttack {
        h.adj.bonus += 0.3 * f.n("c4_rate") * factor;
    }
    if co >= 6 {
        h.adj.bonus += 0.17 * f.n("c6_rate");
        if matches!(h.index, 13 | 14) {
            h.def += 2.5 * f.n("c6_rate");
        }
    }
}
