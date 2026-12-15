use super::*;
use crate::error::finite;

// The row and source order is visible in the details view. Use ordered
// pairs on the wire so both Java and JavaScript can recover that order.
const KEYS: &[&str] = &[
    "hp",
    "atk",
    "def",
    "elemental_mastery",
    "critical",
    "critical_damage",
    "recharge",
    "healing_bonus",
    "incoming_healing_bonus",
    "cooldown_reduction",
    "shield_strength",
    "bonus_pyro",
    "res_pyro",
    "bonus_hydro",
    "res_hydro",
    "bonus_anemo",
    "res_anemo",
    "bonus_electro",
    "res_electro",
    "bonus_dendro",
    "res_dendro",
    "bonus_cryo",
    "res_cryo",
    "bonus_geo",
    "res_geo",
    "bonus_physical",
    "res_physical",
];
type Row = Vec<(String, f64)>;
pub(super) struct Panel {
    rows: BTreeMap<&'static str, Row>,
    hp: f64,
    atk: f64,
    def: f64,
}

pub(super) enum Subs {
    Shown,
    Unique,
    Omit,
}

impl Panel {
    fn add(&mut self, key: &'static str, label: &str, value: f64) {
        let row = self.rows.get_mut(key).expect("known detail row");
        if let Some((_, total)) = row.iter_mut().find(|(name, _)| name == label) {
            *total += value;
        } else {
            row.push((label.to_owned(), value));
        }
    }

    pub(super) fn substat(&self, stat: &str) -> Result<(&'static str, f64)> {
        Ok(match stat.strip_prefix("FIGHT_PROP_").unwrap_or(stat) {
            "HP" | "HPFixed" => ("hp", 1.),
            "ATTACK" | "ATKFixed" => ("atk", 1.),
            "DEFENSE" | "DEFFixed" => ("def", 1.),
            "HP_PERCENT" | "HPPercentage" => ("hp", self.hp),
            "ATTACK_PERCENT" | "ATKPercentage" => ("atk", self.atk),
            "DEFENSE_PERCENT" | "DEFPercentage" => ("def", self.def),
            "ELEMENT_MASTERY" | "ElementalMastery" => ("elemental_mastery", 1.),
            "CRITICAL" | "CriticalRate" => ("critical", 1.),
            "CRITICAL_HURT" | "CriticalDamage" => ("critical_damage", 1.),
            "CHARGE_EFFICIENCY" | "Recharge" => ("recharge", 1.),
            "HEAL_ADD" | "HealingBonus" => ("healing_bonus", 1.),
            "HEALED_ADD" => ("incoming_healing_bonus", 1.),
            "SKILL_CD_MINUS_RATIO" => ("cooldown_reduction", 1.),
            "SHIELD_COST_MINUS_RATIO" => ("shield_strength", 1.),
            "FIRE_ADD_HURT" | "PyroBonus" => ("bonus_pyro", 1.),
            "FIRE_SUB_HURT" => ("res_pyro", 1.),
            "WATER_ADD_HURT" | "HydroBonus" => ("bonus_hydro", 1.),
            "WATER_SUB_HURT" => ("res_hydro", 1.),
            "WIND_ADD_HURT" | "AnemoBonus" => ("bonus_anemo", 1.),
            "WIND_SUB_HURT" => ("res_anemo", 1.),
            "ELEC_ADD_HURT" | "ElectroBonus" => ("bonus_electro", 1.),
            "ELEC_SUB_HURT" => ("res_electro", 1.),
            "GRASS_ADD_HURT" | "DendroBonus" => ("bonus_dendro", 1.),
            "GRASS_SUB_HURT" => ("res_dendro", 1.),
            "ICE_ADD_HURT" | "CryoBonus" => ("bonus_cryo", 1.),
            "ICE_SUB_HURT" => ("res_cryo", 1.),
            "ROCK_ADD_HURT" | "GeoBonus" => ("bonus_geo", 1.),
            "ROCK_SUB_HURT" => ("res_geo", 1.),
            "PHYSICAL_ADD_HURT" | "PhysicalBonus" => ("bonus_physical", 1.),
            "PHYSICAL_SUB_HURT" => ("res_physical", 1.),
            _ => return Err(Failure::unsupported("stat", stat)),
        })
    }
    fn effect(&mut self, stat: &str, amount: f64, label: &str) -> Result<()> {
        if amount == 0.
            || matches!(
                stat,
                "FIGHT_PROP_BASE_HP"
                    | "FIGHT_PROP_BASE_ATTACK"
                    | "FIGHT_PROP_BASE_DEFENSE"
                    | "FIGHT_PROP_ADD_HURT"
            )
        {
            return Ok(());
        }
        let (k, factor) = self.substat(stat)?;
        self.add(k, label, amount * factor);
        Ok(())
    }
    fn group(&mut self, stats: &Stats, label: &str) -> Result<()> {
        for (stat, &value) in stats {
            self.effect(stat, value, label)?;
        }
        Ok(())
    }
    pub(super) fn total(&self, key: &str) -> Result<f64> {
        let row = self
            .rows
            .get(key)
            .ok_or_else(|| Failure::unsupported("targets", key))?;
        finite("roster", key, row.iter().map(|(_, n)| *n).sum())
    }
    pub(super) fn output(self) -> Result<Value> {
        let entries = KEYS
            .iter()
            .map(|&key| (key, &self.rows[key]))
            .collect::<Vec<_>>();
        for (key, values) in &entries {
            for (_, v) in *values {
                finite("roster", key, *v)?;
            }
        }
        Ok(json!(entries))
    }
}

pub(super) fn build(gear: &Equipment, sources: Option<&Sources>, subs: Subs) -> Result<Panel> {
    let c = &gear.character;
    let unit = catalog()
        .characters
        .get(&c.name)
        .ok_or_else(|| Failure::unsupported("character.name", &c.name))?;
    let (cs, stage) = unit
        .base
        .values(c.level, c.ascend)
        .map_err(|e| e.at("character"))?;
    let (arm, ws) = gear.weapon.base()?;
    let attack = ws["FIGHT_PROP_BASE_ATTACK"];
    let mut result = Panel {
        rows: KEYS.iter().map(|&key| (key, Vec::new())).collect(),
        hp: cs["FIGHT_PROP_BASE_HP"],
        atk: cs["FIGHT_PROP_BASE_ATTACK"] + attack,
        def: cs["FIGHT_PROP_BASE_DEFENSE"],
    };
    result.add("hp", "角色基础生命", result.hp);
    result.add("atk", "角色基础攻击", cs["FIGHT_PROP_BASE_ATTACK"]);
    result.add("def", "角色基础防御", result.def);
    result.add("atk", "武器基础攻击", attack);
    result.add("critical", "初始值", 0.05);
    result.add("critical_damage", "初始值", 0.5);
    result.add("recharge", "初始值", 1.);
    if let Some(amount) = unit.base_elemental_mastery {
        result.add("elemental_mastery", "初始值", amount);
    }
    result.group(&cs, "角色副属性")?;
    result.group(&ws, "武器副词条")?;
    for entry in &unit.fixed {
        if entry
            .constellation
            .zip(c.constellation)
            .is_some_and(|(need, have)| have >= need)
        {
            result.group(&entry.stats, "命之座")?;
        }
        if entry.ascension.is_some_and(|n| stage >= n) {
            result.group(&entry.stats, "固有天赋")?;
        }
    }
    if !arm.passive.is_empty() {
        let passive = gear
            .weapon
            .refine
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| arm.passive.get(i))
            .ok_or_else(|| Failure::unsupported("weapon.refine", json!(gear.weapon.refine)))?;
        result.group(passive, "武器被动")?;
    }
    let mut sets = Vec::<(&str, usize)>::new();
    for (index, item) in gear.artifacts.iter().enumerate() {
        let lines = std::iter::once(&item.main_stat).chain(&item.sub_stats);
        for (line, (stat, shown)) in lines.enumerate() {
            let value = match (&subs, line) {
                (_, 0) | (Subs::Shown, _) => *shown,
                (Subs::Unique, _) => rolls::unique(item, stat, *shown)
                    .map_err(|e| e.at(format!("artifacts[{index}]")))?,
                (Subs::Omit, _) => break,
            };
            let label = match sources {
                Some(rows) => rows
                    .get(index)
                    .and_then(|r| r.get(line))
                    .ok_or_else(|| Failure::unsupported("sources", format!("[{index}][{line}]")))?,
                None => "圣遗物词条",
            };
            result
                .effect(stat, value, label)
                .map_err(|e| e.at(format!("artifacts[{index}].line[{line}]")))?;
        }
        if let Some((_, n)) = sets.iter_mut().find(|(name, _)| *name == item.set_name) {
            *n += 1;
        } else {
            sets.push((&item.set_name, 1));
        }
    }
    for (name, n) in sets {
        let bonuses = catalog()
            .sets
            .get(name)
            .ok_or_else(|| Failure::unsupported("set_name", name))?;
        for b in bonuses {
            if n >= b.pieces {
                result.group(&b.stats, &b.label)?;
            }
        }
    }
    Ok(result)
}
