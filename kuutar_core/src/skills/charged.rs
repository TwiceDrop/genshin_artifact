//! Personal stellar and lunar conditions on the shared multi-stat skill table.
//! Capped conversions run against each equipped candidate.
use super::*;

fn veil(s: &State<'_>) -> f64 {
    let limit = if s.c.constellation >= 2 { 5. } else { 3. };
    s.params.n("veil_stacks").min(limit)
}

pub(super) fn nefer_bonuses(s: &State<'_>) -> (f64, f64) {
    (if s.c.constellation >= 1 { 0.6 } else { 0. }, veil(s) * 0.08)
}

pub(super) fn passives(s: &State<'_>, p: &mut Panel) -> Result<()> {
    let c = s.c;
    let co = c.constellation;
    let f = &s.params;
    let mut add = |stat, value| p.add(&c.name, stat, value);
    match c.name.as_str() {
        "Cyno" => {
            if f.flag("after_q") {
                add(ElementalMastery, 100.);
                if co >= 1 && f.flag("stellar_conduct_state") {
                    add(ElementalMastery, 200.);
                }
            }
            if co >= 2 {
                add(ElectroBonus, f.n("c2_stack") * 0.1);
            }
        }
        "Wriothesley" => {
            if c.talent2() {
                add(ATKPercentage, 0.06 * f.n("talent2_stack"));
            }
            if f.flag("stellar_conduct_state") {
                add(EnhanceStellarSuperconduct, 0.3);
            }
        }
        "Flins" => {
            if co >= 4 {
                add(ATKPercentage, 0.2);
            }
            if f.flag("full_moon") {
                add(EnhanceMoonelectro, 0.2);
                if co >= 2 {
                    add(ResMinusElectro, 0.25);
                }
                if co >= 6 {
                    add(ElevateMoonelectro, 0.1);
                }
            }
            if co >= 6 {
                add(ElevateMoonelectro, 0.35);
            }
        }
        "Nefer" => {
            let stacks = veil(s);
            add(ElementalMastery, 100.);
            if stacks >= 3. {
                add(ElementalMastery, 100.);
            }
            if stacks >= 5. {
                add(ElementalMastery, 100.);
            }
            if co >= 4 && f.flag("c4_shadow_dance_active") {
                add(ResMinusDendro, 0.2);
            }
            if co >= 6 && f.flag("full_moon") {
                add(ElevateMoonbloom, 0.15);
            }
        }
        _ => (),
    }
    Ok(())
}

pub(super) fn conversion(s: &State<'_>, conv: &mut Conversion) {
    let c = s.c;
    let f = &s.params;
    match c.name.as_str() {
        "Flins" => {
            let (ratio, cap) = if c.constellation >= 4 {
                (0.10, 220.)
            } else {
                (0.08, 160.)
            };
            conv.add(
                ElementalMasteryExtra,
                Scale::convertible_atk(ratio).cap(cap),
            );
            if f.flag("talent1_active") {
                conv.add(EnhanceMoonelectroBase, Scale::from(ATK, 0.00007).cap(0.14));
            }
        }
        "Ineffa" => {
            if f.flag("em_bonus_active") {
                conv.add(ElementalMasteryExtra, Scale::convertible_atk(0.06));
            }
            if f.flag("moonelectro_relay_active") {
                conv.add(EnhanceMoonelectroBase, Scale::from(ATK, 0.00007).cap(0.14));
            }
            if c.constellation >= 1 {
                conv.add(EnhanceMoonelectro, Scale::from(ATK, 0.00025).cap(0.5));
            }
        }
        "Nefer" if f.flag("talent1_active") => {
            conv.add(
                EnhanceMoonbloomBase,
                Scale::from(ElementalMastery, 0.000175).cap(0.14),
            );
        }
        _ => (),
    }
}

pub(super) fn skill(
    s: &State<'_>,
    opt: &Fields<'_>,
    input: &Input,
    h: &mut Prepared,
) -> Result<()> {
    let c = s.c;
    let co = c.constellation;
    match c.name.as_str() {
        "Cyno" => {
            if co >= 2
                && h.direct.is_some()
                && s.params.flag("after_q")
                && s.params.flag("stellar_conduct_state")
                && !input.buffs.iter().any(|b| {
                    b.name == "CynoC2StellarConduct"
                        && crate::buffs::selected(b, &c.name)
                        && b.config[&b.name]["effect_active"] != false
                })
            {
                // Presets predating the separate reaction counter have only the Electro stack count.
                let stacks = c.params["Cyno"]["c2_stellar_stack"]
                    .as_f64()
                    .unwrap_or_else(|| s.params.n("c2_stack"));
                h.lunar_bonus += 0.16 * stacks;
            }
            if c.talent1() && h.index == 9 && opt.flag("under_judication") {
                h.adj.bonus += 0.35;
            }
            if c.talent2() {
                match h.index {
                    10 => h
                        .shifts
                        .push(Shift::Flat(Scale::from(ReactionMastery, 2.5))),
                    11 => h.hit.def.em = 6.,
                    12..=16 => h
                        .shifts
                        .push(Shift::Flat(Scale::from(ReactionMastery, 1.5))),
                    _ => (),
                }
            }
        }
        "Wriothesley" => {
            let stellar = s.params.flag("stellar_conduct_state");
            let enhanced = h.direct.is_some() || opt.flag("under_chilling_penalty");
            if co >= 1 && stellar && opt.flag("c1_active") {
                match h.index {
                    4 if enhanced => h.adj.bonus += 0.5,
                    14 => h.adj.bonus += 0.5,
                    13 | 15 => h.lunar_bonus += 0.5,
                    _ => (),
                }
            }
            if h.index == 6 && c.talent1() {
                h.adj.bonus += if co >= 1 { 2. } else { 0.5 };
            }
            if c.talent2() && co >= 2 {
                let stacks = s.params.n("talent2_stack");
                if matches!(h.index, 10 | 11) {
                    h.adj.bonus += 0.4 * stacks;
                }
                if stacks == 5. {
                    // The full-stack multiplier composes multiplicatively
                    // with the common ordinary damage multiplier.
                    h.hit.def.atk *= match (stellar, h.index) {
                        (false, 0..=4) => 1.25,
                        (false, 5 | 6) => 1.3,
                        (true, 12 | 13 | 15) => 1.5,
                        _ => 1.,
                    };
                }
            }
            let crit_buff = if stellar {
                (enhanced && h.index <= 4) || matches!(h.index, 12..=15)
            } else {
                h.index == 6 && c.talent1()
            };
            if co >= 6 && crit_buff {
                h.adj.critical_rate += 0.1;
                h.adj.critical_damage += 0.8;
            }
        }
        "Nefer" if h.direct == Some(DirectKind::LunarBloom) => {
            // C1 adds 60% EM to the hit before Veil multiplies the body.
            // A donor's flat prayer stays separate.
            let (c1, veil_bonus) = nefer_bonuses(s);
            h.hit.def.em = (h.hit.def.em + c1) * (1. + veil_bonus);
        }
        _ => (),
    }
    Ok(())
}
