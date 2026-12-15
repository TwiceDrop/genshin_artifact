use super::*;

pub(super) fn passives(s: &State<'_>, p: &mut Panel) -> Result<()> {
    let c = s.c;
    let f = &s.params;
    let co = c.constellation;
    let mut add = |stat, amount| p.add(&c.name, stat, amount);
    match c.name.as_str() {
        "Escoffier" => {
            let count = f.n("hydro_cryo_count") as usize;
            let resistance = [0., 0.05, 0.1, 0.15, 0.55][count];
            add(ResMinusHydro, resistance);
            add(ResMinusCryo, resistance);
            if count == 4 && co >= 1 {
                add(CriticalDamageCryo, 0.6);
            }
            // The published panel records this as fixed ATK, not ATK%.
            if f.flag("after_burst") {
                add(ATKFixed, 0.1382);
            }
        }
        "Faruzan" => {
            const Q: [f64; 15] = [
                0.18, 0.1935, 0.207, 0.225, 0.2385, 0.252, 0.27, 0.288, 0.306, 0.324, 0.342, 0.36,
                0.3825, 0.405, 0.4275,
            ];
            add(AnemoBonus, Q[c.skill3] * f.n("q_ratio"));
        }
        "Skirk" => {
            if co >= 2 && f.flag("c2_atk_bonus") {
                add(ATKPercentage, 0.7);
            }
            if co >= 4 {
                add(
                    ATKPercentage,
                    [0., 0.1, 0.2, 0.4][f.n("death_crossing_stacks") as usize],
                );
            }
        }
        "Furina" => {
            if co >= 2 {
                add(HPPercentage, 0.0035 * f.n("c2_overflow"));
            }
            if f.flag("q_enable") {
                let stacks = f.n("q_fanfare");
                add(BonusBase, stacks * (0.0007 + 0.0002 * c.skill3 as f64));
                add(HealingBonus, stacks * 0.0001 * (c.skill3 + 1) as f64);
            }
        }
        "Vodyanitsa" => {
            if f.flag("e_active") {
                let level = c.skill2 as f64;
                let rate = if level < 10. {
                    0.165 + level * 0.015
                } else {
                    0.3 + (level - 9.) * 0.018
                };
                add(ResMinusHydro, rate);
                add(ResMinusCryo, rate);
            }
            if co >= 2
                && f.flag("c2_active")
                && f.flag("ordinary_mode")
                && (f.flag("on_field") || co >= 6)
            {
                add(CriticalDamageHydro, 0.5);
            }
            if co >= 4 {
                add(HPPercentage, 0.2 * f.n("c4_stacks"));
            }
            if co >= 6 && f.flag("song_active") {
                add(HydroBonus, 0.6);
            }
        }
        "Diona" => {
            if co >= 6 {
                add(HPPercentage, 0.25);
                if f.flag("hp_below_50") {
                    add(IncomingHealingBonus, 0.3);
                } else {
                    add(ElementalMastery, 200.);
                }
            }
            if co >= 2 {
                add(BonusElementalSkill, 0.15);
            }
        }
        "HuTao" if c.talent2() && f.flag("le_50") => add(PyroBonus, 0.33),
        "Yoimiya" if c.talent1() => add(PyroBonus, 0.02 * f.n("talent1_level")),
        "Wanderer" if c.talent1() => {
            if f.flag("e_pyro") {
                add(ATKPercentage, 0.3);
            }
            if f.flag("e_cryo") {
                add(CriticalRate, 0.2);
            }
        }
        _ => (),
    }
    Ok(())
}

pub(super) fn conversion(s: &State<'_>, conv: &mut Conversion) {
    let c = s.c;
    match c.name.as_str() {
        "Vodyanitsa" => {
            let f = &s.params;
            if c.constellation >= 1 && f.flag("c1_active") {
                conv.add(ATKFixed, Scale::from(HP, 0.008));
            }
            if c.talent2() && f.flag("song_active") && f.flag("ordinary_mode") && f.flag("on_field")
            {
                conv.add(
                    ExtraDmgHydro,
                    Scale::from(HP, 0.14).above(40000.).cap(3500.),
                );
            }
        }
        "Mona" if c.talent2() => conv.add(HydroBonus, Scale::from(Recharge, 0.2)),
        "RaidenShogun" if c.talent2() => {
            conv.add(ElectroBonus, Scale::from(Recharge, 0.4).above(1.))
        }
        _ => (),
    }
}

pub(super) fn skill(s: &State<'_>, opt: &Fields<'_>, row: &Row, h: &mut Prepared) -> Result<()> {
    let c = s.c;
    let co = c.constellation;
    let role = c.name.as_str();
    if let Some(term) = &row.infused {
        let enabled = match role {
            "Wriothesley" => h.direct.is_some() || opt.flag("under_chilling_penalty"),
            "Wanderer" => opt.flag("e_enabled"),
            "Yoimiya" => opt.flag("after_e"),
            _ => return Err(Failure::unsupported("skill.infused", role)),
        };
        if enabled {
            h.hit.def.atk *= term.at(c);
        }
    }
    match role {
        "Amber" if co >= 2 && h.name == "E1" && opt.flag("manual_detonation") => {
            h.hit.def.atk *= 3.
        }
        "Citlali" if c.talent2() => {
            if h.name == "E2" {
                h.hit.def.em = 0.9;
            }
            if h.name == "Q1" {
                h.hit.def.em = 12.;
            }
        }
        "Mavuika" => {
            const BURST: [f64; 15] = [
                0.016, 0.0172, 0.0184, 0.02, 0.0212, 0.0224, 0.024, 0.0256, 0.0272, 0.0288, 0.0304,
                0.032, 0.034, 0.036, 0.038,
            ];
            const NORMAL: [f64; 15] = [
                0.00258, 0.00279, 0.003, 0.0033, 0.00351, 0.00375, 0.00408, 0.00441, 0.00474,
                0.0051, 0.00546, 0.00582, 0.00618, 0.00654, 0.0069,
            ];
            let (extra, spirit) = match h.index {
                10..=14 => (0.6, NORMAL[c.skill3]),
                16 | 17 => (0.9, 2. * NORMAL[c.skill3]),
                19 => (1.2, BURST[c.skill3]),
                _ => (0., 0.),
            };
            if co >= 2 {
                h.hit.def.atk += extra * s.params.n("c2_rate");
            }
            if opt.supplied("after_q") && opt.flag("after_q") {
                h.hit.def.atk += spirit * s.params.n("fighting_spirit");
            }
        }
        "Mona" if h.index == 4 && co >= 6 => {
            h.adj.bonus += 0.6 * opt.n("c6_charged_stack");
            if opt.flag("c6_omen") {
                h.hit.def.atk *= 2.;
            }
        }
        "Faruzan" if h.element == Anemo && c.talent2() => h.shifts.push(Shift::Flat(Scale::from(
            ATKBase,
            0.32 * opt.n("talent2_ratio"),
        ))),
        "Furina" => {
            if h.index < 8 && co >= 6 && opt.flag("c6_after_e") {
                h.hp += if opt.flag("c6_pneuma") { 0.43 } else { 0.18 };
                h.element = Hydro;
            }
            if (10..=12).contains(&h.index) {
                h.hp *= 1. + 0.1 * opt.n("hp_above50_count");
                if c.talent2() {
                    h.shifts
                        .push(Shift::Bonus(Scale::from(HP, 0.007).thousands().cap(0.28)));
                }
            }
        }
        "Skirk" => {
            let n = s.params.n("death_crossing_stacks") as usize;
            if matches!(h.index, 15 | 16) {
                const PER_POINT: [f64; 15] = [
                    0.1932, 0.2077, 0.2222, 0.2415, 0.256, 0.2705, 0.2899, 0.3092, 0.3285, 0.3478,
                    0.3671, 0.3865, 0.4106, 0.4348, 0.4589,
                ];
                let points =
                    (opt.n("cunning_stacks") - 50.).clamp(0., if co >= 2 { 22. } else { 12. });
                h.hit.def.atk =
                    (h.hit.def.atk + points * PER_POINT[c.skill3]) * [1., 1.05, 1.15, 1.6][n];
            } else if (9..=14).contains(&h.index) && opt.flag("seven_phase_mode") {
                h.hit.def.atk *= [1., 1.10, 1.20, 1.70][n];
                let rifts = opt.n("void_rift_count") as usize;
                h.adj.bonus += [0., 0.006, 0.008, 0.01][rifts] * (11 + c.skill3) as f64;
            }
        }
        "Vodyanitsa" => {
            if h.index == 10 && co >= 4 && opt.flag("low_hp_heal") {
                h.amount = 1.5;
            }
            if h.index == 11 && s.params.flag("song_active") {
                const SONG: [f64; 15] = [
                    0.48, 0.516, 0.552, 0.6, 0.636, 0.672, 0.72, 0.768, 0.816, 0.864, 0.912, 0.96,
                    1.02, 1.08, 1.14,
                ];
                h.hp *= 1. + SONG[c.skill3];
            }
        }
        "Diona" => {
            if h.index == 10 && co >= 2 {
                h.hit.def.atk *= 1.15;
            }
            if h.index == 11 {
                h.amount = if opt.n("hold") == 1. { 1.75 } else { 1. };
                if co >= 2 {
                    h.amount *= 1.15;
                }
            }
        }
        "Yoimiya" if h.index < 5 && opt.flag("after_e") => h.element = Pyro,
        "Razor" if (12..=15).contains(&h.index) => {
            h.hit.def.atk *= book(role)?.row(h.index - 12)?.atk_ratio.at(c);
            if s.params.flag("magus") {
                h.hit.def.atk += 0.7;
            }
        }
        "Varesa" if s.params.flag("passion") && matches!(h.index, 0..=6 | 14 | 16) => {
            let alt = h.index + if h.index <= 6 { 7 } else { 1 };
            h.hit.def.atk = book(role)?.row(alt)?.atk_ratio.at(c);
        }
        "ShikanoinHeizou" if h.index == 6 => {
            let rows = &book(role)?.rows;
            let mut last = c.clone();
            last.skill1 = c.skill2;
            h.hit.def.atk =
                rows[3].atk_ratio.at(c) + rows[4].atk_ratio.at(c) + rows[5].atk_ratio.at(&last);
        }
        _ => (),
    }
    Ok(())
}
