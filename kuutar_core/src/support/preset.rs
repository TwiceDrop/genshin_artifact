//! Decode the two generations of saved source settings on the donor copy.
//! Match 7.3's preview-7201-config, vesna-facade and weapon input conventions.
//! Keep unrecognised fields for the normal Loadout diagnostics.
use crate::input::{Character, Weapon};
use serde_json::{json, Map, Value};

pub(super) fn character(c: &mut Character) {
    let defaults = match c.name.as_str() {
        "Mitya" => {
            json!({"core_mode":2,"beacons":4,"crit_stacks":4,"on_field":true,"polestar":true,"field_hits":0})
        }
        "Valeriy" => json!({"radiance":true,"directive":false,"momentum":40,"shield_overflow":0,
            "c2_active":false,"c6_active":false,"on_field":true}),
        "Vesna" => {
            json!({"stance":false,"radiance":false,"disciplinary_stacks":0,"anemo_cryo_count":1,"other_count":0})
        }
        _ => return,
    };
    if c.params == "NoConfig" {
        c.params = json!({(&c.name):defaults});
    } else if let Some(saved) = c.params.get_mut(&c.name).and_then(Value::as_object_mut) {
        if c.name == "Vesna" {
            // Retired placement switch for a damage term. It never modified ATK.
            saved.remove("flat_inside_discipline");
        }
        for (k, v) in defaults.as_object().unwrap() {
            saved.entry(k.as_str()).or_insert_with(|| v.clone());
        }
    }
}

// A separate switch may explicitly enable a zero-coverage grant. This is
// distinct from an absent effect in the source list and for manual overrides.
pub(super) enum Grant {
    None,
    Attack { rate: f64, magus: bool },
    Damage { rate: f64 },
    Bloom,
}

fn rate(value: &Value, label: &str) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|n| (0.0..=1.0).contains(n))
        .ok_or_else(|| format!("{label} 覆盖率应为0～1"))
}

fn rename(p: &mut Map<String, Value>, from: &str, to: &str, default: Value) {
    if let Some(v) = p.remove(from).filter(|v| !v.is_null()) {
        p.insert(to.into(), v);
    }
    p.entry(to).or_insert(default);
}

// The saved preset contract checks explicit overlap even when one switch is
// off. A zero passive on the donor's own panel would hide that input error.
fn nightweaver(p: &mut Map<String, Value>) -> Result<Grant, String> {
    rename(p, "skill_active", "northernmost_runo_active", json!(false));
    rename(
        p,
        "lunar_bloom_active",
        "crescent_verse_active",
        json!(false),
    );
    let skill_on = p["northernmost_runo_active"]
        .as_bool()
        .ok_or("纺夜天镜 skill_active 开关无效")?;
    let lunar_on = p["crescent_verse_active"]
        .as_bool()
        .ok_or("纺夜天镜 lunar_bloom_active 开关无效")?;
    let skill = rate(
        p.entry("skill_rate").or_insert(json!(1)),
        "纺夜天镜 skill_rate",
    )?;
    let lunar = rate(
        p.entry("lunar_rate").or_insert(json!(1)),
        "纺夜天镜 lunar_rate",
    )?;
    let skill = if skill_on { skill } else { 0. };
    let lunar = if lunar_on { lunar } else { 0. };
    let lo = (skill + lunar - 1.).max(0.);
    let hi = skill.min(lunar);
    let overlap = p.entry("overlap_rate").or_insert(json!(-1)).as_f64();
    if overlap == Some(-1.) {
        if hi - lo >= 1e-12 {
            return Err(
                "两个状态均为部分覆盖，请填写同时生效比例；不能仅凭各自覆盖率推算重叠。".into(),
            );
        }
    } else if !overlap.is_some_and(|v| (0.0..=1.0).contains(&v) && v >= lo - 1e-9 && v <= hi + 1e-9)
    {
        return Err(format!("两状态同时生效比例须在 {lo}～{hi} 之间"));
    }
    Ok(if hi > 0. { Grant::Bloom } else { Grant::None })
}

pub(super) fn weapon(w: &mut Weapon) -> Result<Grant, String> {
    let name = w.name.as_str();
    if !matches!(
        name,
        "HymnOfTheMaelstrom"
            | "BeyondTheChrysalis"
            | "AthameArtis"
            | "AngelosHeptades"
            | "NightweaversLookingGlass"
    ) {
        return Ok(Grant::None);
    }
    if w.params == "NoConfig" {
        w.params = json!({(name):{}});
    }
    let Some(p) = w.params.get_mut(name).and_then(Value::as_object_mut) else {
        return Ok(Grant::None);
    };
    match name {
        "HymnOfTheMaelstrom" => {
            p.entry("on_field").or_insert(json!(true));
            p.entry("boosted").or_insert(json!(false));
            let layers = p.entry("stacks").or_insert(json!(0));
            if !layers
                .as_f64()
                .is_some_and(|n| n.fract() == 0. && (0.0..=3.0).contains(&n))
            {
                return Err("蜜酿层数应为 0～3 的整数".into());
            }
            let hp = p.entry("hp").or_insert(json!(0));
            if !hp.as_f64().is_some_and(|n| (0.0..=500000.0).contains(&n)) {
                return Err("特效来源最终生命值应为 0～500000".into());
            }
        }
        "BeyondTheChrysalis" => {
            p.entry("on_field").or_insert(json!(true));
            p.entry("plenty_rate").or_insert(json!(0));
            for (wind, key) in [("loyal_wind", "loyal_rate"), ("rebel_wind", "rebel_rate")] {
                let active = p.remove(wind).is_some_and(|v| v == true);
                p.entry(key).or_insert(json!(if active { 100 } else { 0 }));
            }
            for key in ["loyal_rate", "rebel_rate", "plenty_rate"] {
                if !p[key].as_f64().is_some_and(|n| (0.0..=100.0).contains(&n)) {
                    return Err("BUFF 覆盖率（%）应为 0～100".into());
                }
            }
        }
        "AthameArtis" | "AngelosHeptades" => {
            let sword = name == "AthameArtis";
            let (switch, field, label) = if sword {
                ("burst_hit", "rate", "黑蚀")
            } else {
                ("shield_active", "shield_rate", "尘光七谕")
            };
            let enabled = p.get(field).and_then(Value::as_f64).is_some_and(|n| n > 0.);
            let active = p
                .remove(switch)
                .filter(|v| !v.is_null())
                .unwrap_or(json!(enabled))
                .as_bool()
                .ok_or_else(|| format!("{label} {switch} 开关无效"))?;
            if !sword {
                rename(p, "rate", "shield_rate", json!(1));
            } else {
                p.entry("rate").or_insert(json!(1));
                rename(p, "secret_rite", "magus", json!(false));
            }
            let magus = sword && p["magus"].as_bool().ok_or("黑蚀 secret_rite 开关无效")?;
            let rate = rate(&p[field], &format!("{label} rate"))?;
            if !active {
                p.insert(field.into(), json!(0));
            } else if sword {
                return Ok(Grant::Attack { rate, magus });
            } else {
                return Ok(Grant::Damage { rate });
            }
        }
        "NightweaversLookingGlass" => return nightweaver(p),
        _ => unreachable!(),
    }
    Ok(Grant::None)
}
