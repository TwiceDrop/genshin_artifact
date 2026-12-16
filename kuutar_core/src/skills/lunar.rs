//! Moon-related personal effects. Donor values for a real party are computed
//! at the event boundary. Manual single-character coverage remains explicit.
use super::*;

pub(crate) const SONG_GEO: [f64; 15] = [
    0.336, 0.3612, 0.3864, 0.42, 0.4452, 0.4704, 0.504, 0.5376, 0.5712, 0.6048, 0.6384, 0.672,
    0.714, 0.756, 0.798,
];
pub(crate) const SONG_LUNAR: [f64; 15] = [
    2.2592, 2.4286, 2.5981, 2.824, 2.9934, 3.1629, 3.3888, 3.6147, 3.8406, 4.0666, 4.2925, 4.5184,
    4.8008, 5.0832, 5.3656,
];
pub(crate) const PARTY_GEO: [f64; 4] = [0., 0.07, 0.14, 0.24];
pub(crate) const PARTY_LUNAR: [f64; 4] = [0., 0.48, 0.96, 1.6];
pub(crate) const MOON_ASCENSION: [f64; 7] = [0., 0.015, 0.085, 0.10, 0.115, 0.13, 0.20];

pub(super) fn passives(s: &State<'_>, p: &mut Panel) -> Result<()> {
    let c = s.c;
    let co = c.constellation;
    let f = &s.params;
    let mut add = |key, value| p.add(&c.name, key, value);
    match c.name.as_str() {
        "Zibai" => {
            add(DEFPercentage, 0.15 * f.n("other_geo"));
            add(ElementalMastery, 60. * f.n("hydro"));
            if co >= 2 && f.flag("interval_mode") {
                add(EnhanceMoonCrystallize, 0.3);
            }
        }
        "Linnea" => {
            add(ResMinusGeo, 0.15 * f.n("talent2_mode"));
            if co >= 2 {
                let v = 0.4 * f.n("c2_geo_hydro_crit_damage_rate");
                add(CriticalDamageGeo, v);
                add(CriticalDamageHydro, v);
            }
            if co >= 4 {
                add(DEFPercentage, 0.25 * f.n("c4_mode") * f.n("c4_rate"));
            }
            if co >= 6 && f.flag("c6_full_moon") {
                add(ElevateMoonCrystallize, 0.25);
            }
        }
        "Illuga" => {
            if f.flag("p2_buff_active") {
                add(CriticalGeo, if co >= 6 { 0.1 } else { 0.05 });
                add(CriticalDamageGeo, if co >= 6 { 0.3 } else { 0.1 });
                if f.flag("full_moon") {
                    add(ElementalMastery, if co >= 6 { 80. } else { 50. });
                }
            }
            if co >= 4 && f.flag("q_buff_active") {
                add(DEFFixed, 200.);
            }
        }
        "Columbina" => {
            if c.talent1() {
                add(CriticalRate, 0.05 * f.n("p2_stacks"));
            }
            if f.flag("lunar_domain_active") {
                add(EnhanceMoonReaction, 0.13 + 0.03 * c.skill3 as f64);
            }
            if co >= 2 && f.flag("c2_active") {
                add(HPPercentage, 0.4);
            }
            if co >= 6 && f.flag("c6_active") {
                for key in [
                    CriticalDamageHydro,
                    CriticalDamageGeo,
                    CriticalDamageDendro,
                    CriticalDamageElectro,
                ] {
                    add(key, 0.8);
                }
            }
            for key in [ElevateMoonelectro, ElevateMoonCrystallize, ElevateMoonbloom] {
                add(key, MOON_ASCENSION[co as usize]);
            }
        }
        "Aino" if co >= 6 && f.flag("c6_enable") => {
            let v = if f.flag("full_moon") { 0.35 } else { 0.15 };
            for key in [
                EnhanceBloom,
                EnhanceElectroCharged,
                EnhanceMoonelectro,
                EnhanceMoonbloom,
                EnhanceMoonCrystallize,
            ] {
                add(key, v);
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
        "Zibai" | "Linnea" => {
            if f.flag("talent1_enabled") {
                conv.add(
                    EnhanceMoonCrystallizeBase,
                    Scale::from(DEF, 0.00007).cap(0.14),
                );
            }
            if c.name == "Linnea" {
                if f.flag("talent3_enabled") {
                    conv.add(ElementalMastery, Scale::from(DEF, 0.05).cap(150.));
                }
                if c.constellation >= 1 {
                    let rate = f.n("c1_record_mooncrystallize_rate");
                    let amount = if c.constellation >= 6 { 2.25 } else { 0.75 };
                    conv.add(ExtraDmgMoonCrystallize, Scale::from(DEF, amount * rate));
                }
            }
        }
        "Illuga" if f.flag("q_buff_active") => {
            let party = f.n("team_hydro_geo_count") as usize;
            conv.add(
                ExtraDmgGeo,
                Scale::from(ReactionMastery, SONG_GEO[c.skill3] + PARTY_GEO[party]),
            );
            conv.add(
                ExtraDmgDirectMoonCrystallize,
                Scale::from(ReactionMastery, SONG_LUNAR[c.skill3] + PARTY_LUNAR[party]),
            );
        }
        "Columbina" => {
            if f.flag("p1_max_hp_stack") {
                for key in [
                    EnhanceMoonelectroBase,
                    EnhanceMoonbloomBase,
                    EnhanceMoonCrystallizeBase,
                ] {
                    conv.add(key, Scale::from(HP, 0.000002).cap(0.07));
                }
            }
            if c.constellation >= 2 && f.flag("c2_active") {
                match f.n("gravity_type") as usize {
                    1 => conv.add(ATKFixed, Scale::from(HP, 0.01)),
                    2 => conv.add(ElementalMastery, Scale::from(HP, 0.0035)),
                    3 => conv.add(DEFFixed, Scale::from(HP, 0.01)),
                    _ => (),
                }
            }
        }
        _ => (),
    }
}

pub(super) fn skill(s: &State<'_>, opt: &Fields<'_>, h: &mut Prepared) -> Result<()> {
    let c = s.c;
    let co = c.constellation;
    let f = &s.params;
    match c.name.as_str() {
        "Zibai" => {
            if co >= 4 && h.index == 13 {
                h.def *= 1. + 1.5 * f.n("c4_rate");
            }
            if h.direct.is_none() {
                return Ok(());
            }
            if h.index == 15 {
                let mut ratio = if c.talent2() {
                    0.6 * f.n("kick2_rate")
                } else {
                    0.
                };
                if co >= 1 {
                    let rate = opt.n("c1_rate");
                    h.lunar_bonus += 2.2 * if rate > 0. { rate } else { f.n("c1_rate") };
                }
                if co >= 2 && c.talent2() {
                    ratio += 5.5 * f.n("c2_talent2_rate");
                }
                h.shifts.push(Shift::Flat(Scale::from(DEF, ratio)));
            }
            if co >= 6 {
                h.elevation += 0.016 * f.n("c6_light_excess");
            }
        }
        "Linnea" if h.index == 10 && h.direct.is_some() => {
            if co >= 1 {
                let stated = opt.n("c1_record_mega_layers");
                let layers = if stated > 0. {
                    stated
                } else {
                    f.n("c1_record_mega_layers")
                };
                let ratio = (1.5 * layers - 0.75).max(0.) * if co >= 6 { 3. } else { 1. };
                h.shifts.push(Shift::Flat(Scale::from(DEF, ratio)));
            }
            if co >= 2 {
                h.adj.critical_damage += 1.5 * f.n("c2_mega_crit_damage_rate");
            }
        }
        "Columbina" if h.direct.is_some() && co >= 4 && f.flag("c4_active") => {
            let kind = f.n("gravity_type") as usize;
            if kind > 0 && h.index == kind + 9 {
                h.shifts.push(Shift::Flat(Scale::from(
                    HP,
                    if kind == 2 { 0.025 } else { 0.125 },
                )));
            }
        }
        _ => (),
    }
    Ok(())
}
