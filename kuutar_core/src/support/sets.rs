//! Automatic options describe eligible candidates. The actual piece counts
//! and overlap with teammate sets are resolved by Loadout for each candidate.
use crate::{catalog, timeline::Element, Failure, Result};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

fn element(name: &str) -> Option<Element> {
    // Only intrinsic data is read here. No saved level is needed to identify an element.
    catalog::character(name, 1, false).map(|role| role.element)
}

fn moonsign(name: &str) -> bool {
    matches!(
        name,
        "Aino"
            | "Columbina"
            | "Flins"
            | "Illuga"
            | "Ineffa"
            | "Jahoda"
            | "Lauma"
            | "Linnea"
            | "Nefer"
            | "Zibai"
    )
}

fn field_index(element: Element) -> u8 {
    use Element::*;
    match element {
        Electro => 1,
        Pyro => 2,
        Cryo => 3,
        Dendro => 4,
        Geo => 5,
        Anemo => 6,
        Hydro => 7,
        Physical => 0,
    }
}

pub(super) fn automatic(
    wearer: &str,
    sources: &HashSet<String>,
    saved: Option<&Map<String, Value>>,
) -> Result<Value> {
    use Element::*;
    let own = element(wearer).ok_or_else(|| Failure::unsupported("character.name", wearer))?;
    let mut party = HashSet::from([own]);
    let mut same = 0;
    let mut different = 0;
    let mut moon = u8::from(moonsign(wearer));
    for source in sources {
        if source == wearer {
            continue;
        }
        if let Some(other) = element(source) {
            party.insert(other);
            if other == own {
                same += 1;
            } else {
                different += 1;
            }
            moon += u8::from(moonsign(source));
        }
    }
    let moon = moon.min(2);
    let magus = |name: &str| {
        matches!(
            name,
            "Albedo"
                | "Durin"
                | "Fischl"
                | "Klee"
                | "Lohen"
                | "Mona"
                | "Nicole"
                | "Prune"
                | "Razor"
                | "Sucrose"
                | "Varka"
                | "Venti"
        )
    };
    let magic = magus(wearer);
    let secret_arts = magic && sources.iter().any(|s| s != wearer && magus(s));
    let night = u8::from(matches!(
        wearer,
        "Kachina"
            | "Mualani"
            | "Kinich"
            | "Xilonen"
            | "Chasca"
            | "Ororon"
            | "Citlali"
            | "Mavuika"
            | "Iansan"
            | "Varesa"
            | "Ifa"
            | "AetherPyro"
            | "LuminePyro"
    ));
    let hunter = matches!(wearer, "Neuvillette" | "Wriothesley") || sources.contains("Furina");
    let navia = u8::from(wearer == "Navia");
    let conduct =
        matches!(own, Electro | Cryo) && party.contains(&Electro) && party.contains(&Cryo);
    let mut enablers = sources
        .iter()
        .map(String::as_str)
        .chain([wearer])
        .filter_map(|name| crate::rotation::catalog().get(name));
    let stellar_conduct = conduct && enablers.clone().any(|c| c.conduct);
    let stellar_swirl = own == Anemo && party.contains(&Cryo) && enablers.any(|c| c.swirl);
    // Direct stellar hits also trigger Furnace without a reaction.
    let direct_stellar = matches!(
        wearer,
        "AetherCryo"
            | "Anastasya"
            | "Cyno"
            | "Danica"
            | "LumineCryo"
            | "Mitya"
            | "Odette"
            | "Qiqi"
            | "Sandrone"
            | "Vesna"
            | "Wriothesley"
            | "YaeMiko"
            | "YumemizukiMizuki"
    );
    let mut config = saved.cloned().unwrap_or_default();
    // Keep the selected element. A teammate's Swirl cannot trigger the
    // wearer's resistance reduction.
    for (key, active) in [
        ("config_viridescent_venerer", own == Anemo),
        ("config_archaic_petra", own == Geo),
    ] {
        let mut options = saved
            .and_then(|s| s.get(key))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        options.insert("rate".into(), json!(u8::from(active)));
        if key == "config_viridescent_venerer" && stellar_swirl {
            options.insert("element".into(), json!("Cryo"));
        }
        config.insert(key.into(), Value::Object(options));
    }
    let mut set = |name: &str, options: Value| {
        config.insert(format!("config_{name}"), options);
    };
    let rate = |active: bool| json!({"rate":u8::from(active)});
    set("crimson_witch_of_flames", json!({"level":1.5}));
    set("thundersoother", rate(party.contains(&Electro)));
    set("lavawalker", rate(party.contains(&Pyro)));
    set("noblesse_oblige", rate(true));
    if wearer == "KamisatoAyaka" {
        set("blizzard_strayer", json!({"critical_bonus":0.4}));
    }
    set("heart_of_depth", rate(true));
    set("tenacity_of_the_millelith", rate(true));
    if wearer == "Eula" {
        set("pale_flame", json!({"avg_level":2,"full_rate":1}));
    }
    if wearer == "Yoimiya" {
        set("shimenawas_reminiscence", rate(true));
    }
    if matches!(
        wearer,
        "Albedo"
            | "AratakiItto"
            | "Chiori"
            | "Gorou"
            | "Illuga"
            | "Kachina"
            | "Linnea"
            | "Noelle"
            | "Xilonen"
            | "Yunjin"
            | "Zibai"
    ) {
        set("husk_of_opulent_dreams", json!({"level":4}));
    }
    if wearer == "Xiao" {
        set("vermillion_hereafter", json!({"rate_q":1,"stack":4}));
    }
    set("deepwood_memories", rate(own == Dendro));
    set(
        "gilded_dreams",
        json!({
            "same_count":same.min(3), "diff_count":different.min(3), "rate":u8::from(same + different > 0)
        }),
    );
    set(
        "marechaussee_hunter",
        json!({"stack":if hunter {3} else {0}}),
    );
    set(
        "golden_troupe",
        rate(matches!(wearer, "Fischl" | "Furina" | "YaeMiko")),
    );
    set(
        "nighttime_whispers_in_the_echoing_woods",
        json!({"rate1":navia,"rate2":navia}),
    );
    set(
        "fragment_of_harmonic_whimsy",
        json!({"level":if matches!(wearer,"Arlecchino"|"Clorinde") {3} else {0}}),
    );
    set(
        "unfinished_reverie",
        rate(party.contains(&Pyro) && party.contains(&Dendro)),
    );
    if matches!(wearer, "Varesa" | "Xiao" | "Gaming" | "Xianyun") {
        set("long_nights_oath", json!({"level":5}));
    }
    if wearer == "Skirk" {
        set("finale_of_the_deep_galleries", json!({"rate1":1,"rate2":1}));
    }
    for name in ["realm_mirror_night", "spin_moon_serenade"] {
        set(
            name,
            json!({"moon_state":moon,"moon_reaction_bonus":u8::from(moon>0)}),
        );
    }
    set(
        "aubade_of_morningstar_and_moon",
        json!({
            "rate":u8::from(matches!(wearer,"Columbina"|"Ineffa"|"Linnea")), "is_ascendant_gleam":moon==2
        }),
    );
    set(
        "a_day_carved_from_rising_winds",
        json!({"rate":1,"is_completed_witch_homework":magic}),
    );
    set(
        "obsidian_codex",
        json!({"set2_rate":night,"set4_rate":night}),
    );
    set(
        "heavens_gift",
        json!({
            "rate":u8::from(magic), "is_completed_witch_homework":magic, "is_secret_arts":secret_arts,
            "on_field_element":if magic {field_index(own)} else {0}
        }),
    );
    set("disenchantment_in_deep_shadow", rate(conduct));
    set("epochal_advent", rate(true));
    set("scarlet_proof", rate(stellar_swirl));
    set(
        "heart_of_the_furnace",
        rate(direct_stellar || stellar_conduct || stellar_swirl),
    );
    Ok(Value::Object(config))
}
