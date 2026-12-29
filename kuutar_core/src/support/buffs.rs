//! The linker exports source panels, not changes to the recipient's stats.
//! The same manual buff rules consume these entries in every calculation.
use super::preset::Grant;
use crate::{
    input::{Character, Input, Weapon},
    panel::{Panel, Stat::*},
};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize)]
pub(super) struct Effect<'a> {
    pub(super) name: &'static str,
    pub(super) source_character: &'a str,
    pub(super) source_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) source_effect: Option<String>,
    config: Value,
}

struct Donor<'a> {
    id: &'a str,
    character: &'a Character,
    weapon: &'a Weapon,
    panel: &'a Panel,
    triggers: &'a Value,
    front: bool,
    effects: Vec<Effect<'a>>,
}

impl<'a> Donor<'a> {
    fn emit(&mut self, name: &'static str, params: Value, key: Option<String>) {
        let config = if params.is_null() {
            json!("NoConfig")
        } else {
            json!({(name):params})
        };
        self.effects.push(Effect {
            name,
            source_character: &self.character.name,
            source_id: self.id,
            source_effect: key,
            config,
        });
    }

    fn named(&mut self, name: &'static str, params: Value) {
        self.emit(name, params, Some(format!("{}:{name}", self.id)));
    }

    fn equipment(&mut self, grant: Grant, secret_arts_recipient: bool) -> Result<(), String> {
        let w = self.weapon;
        let tier = usize::from(w.refine - 1);
        // The donor's own passive was already applied by Loadout. Only the
        // separate active-party-member effects are exported here.
        match grant {
            Grant::Attack { rate, magus } if self.front => {
                let amount =
                    [0.16, 0.20, 0.24, 0.28, 0.32][tier] * if magus { 1.75 } else { 1. } * rate;
                self.emit(
                    "ATKPercentage",
                    json!({"p":amount * 100.}),
                    Some(format!("{}:AthameArtis:team-attack", self.id)),
                );
            }
            Grant::Damage { rate } if self.front || secret_arts_recipient => {
                let rate = if self.front { rate } else { rate * 0.5 };
                let increment = [0.10, 0.13, 0.16, 0.19, 0.22][tier];
                let cap = [0.26, 0.34, 0.42, 0.50, 0.58][tier];
                let amount = (self.panel[ATK] / 1000. * increment).min(cap) * rate;
                self.emit(
                    "CustomBonus",
                    json!({"p":amount * 100.}),
                    Some(format!("{}:AngelosHeptades:team-damage", self.id)),
                );
            }
            Grant::Bloom => {
                return Err(format!(
                    "{} 的队友绽放／月绽放增伤尚未接入目标反应乘区，不能用于队伍配装。",
                    w.name
                ));
            }
            _ => {}
        }
        Ok(())
    }

    fn qiqi(&mut self) {
        if self.triggers["qiqiTalisman"] == true {
            self.named("QiqiTalent2StellarConduct", Value::Null);
        }
        if self.character.constellation >= 6 && self.front && self.triggers["qiqiC6"] == true {
            self.named("QiqiC6StellarConduct", json!({"atk":self.panel[ATK]}));
        }
    }

    fn odette(&mut self) -> Result<(), String> {
        let c = self.character;
        let mode = setting(&self.triggers["odetteRadianceMode"], 0.);
        if mode.fract() != 0. || !(0.0..=2.0).contains(&mode) {
            return Err("奥黛塔辉映状态无效".into());
        }
        let stacks = setting(&self.triggers["odetteStacks"], 0.);
        let limit = if c.constellation >= 1 { 6. } else { 4. };
        if stacks.fract() != 0. || !(0.0..=limit).contains(&stacks) {
            return Err("奥黛塔受益华彩层数超出当前命座上限".into());
        }
        let (mode, stacks) = (mode as u8, stacks as u8);
        if mode != 0 && self.triggers["odetteBlessing"] == true {
            self.named(
                "OdetteTalent1",
                json!({"atk":self.panel[ATK],"radiance_mode":mode}),
            );
        }
        if c.talent1() && self.triggers["odetteSplendor"] == true && stacks > 0 {
            self.named("OdetteMarvelousSplendor", json!({"stacks":stacks}));
            if c.constellation >= 2 {
                self.named("OdetteC2MarvelousSplendor", json!({"stacks":stacks}));
            }
            if c.constellation >= 6 {
                self.named("OdetteC6MarvelousSplendor", Value::Null);
            }
        }
        if c.constellation >= 2 && self.triggers["odetteDouble"] == true && mode != 0 {
            self.named("OdetteC2SoloDance", json!({"radiance_mode":mode}));
        }
        if c.constellation >= 4 && self.triggers["odetteDream"] == true {
            self.named("OdetteC4SnowSwanDream", json!({"burst_level":c.skill3 + 1}));
        }
        Ok(())
    }

    fn sandrone(&mut self) {
        if self.triggers["sandroneBlessing"] == true {
            self.named("SandroneTalent1", json!({"atk":self.panel[ATK]}));
        }
        if self.character.constellation >= 1 && self.triggers["sandroneC1"] == true {
            self.named("SandroneC1", Value::Null);
        }
    }

    fn vesna(&mut self) {
        if self.character.params["Vesna"]["radiance"] == true
            && self.triggers["vesnaTalentActive"] == true
        {
            let coverage = setting(&self.triggers["vesnaTalentCoverage"], 1.);
            self.emit(
                "VesnaTalent1",
                json!({"atk":self.panel[ATK],"coverage":coverage}),
                None,
            );
        }
    }

    fn vodyanitsa(&mut self, stellar: bool) {
        let c = self.character;
        let p = &c.params["Vodyanitsa"];
        let song = p["song_active"] == true;
        // These older entries use source_id + name as their identity. All
        // carry the five original fields, even when only one is consumed.
        let common = json!({
            "hp":self.panel[HP], "constellation":c.constellation, "e_level":c.skill2 + 1,
            "on_field":self.front, "ordinary_mode":!stellar
        });
        for (name, active) in [
            ("VodyanitsaE", p["e_active"] == true),
            ("VodyanitsaA4", song && self.triggers["a4Active"] == true),
            ("VodyanitsaA1", self.triggers["a1Active"] == true),
            (
                "VodyanitsaC1",
                c.constellation >= 1 && p["c1_active"] == true,
            ),
            (
                "VodyanitsaC2",
                c.constellation >= 2 && p["c2_active"] == true,
            ),
            ("VodyanitsaC6", c.constellation >= 6 && song),
        ] {
            if active {
                self.emit(name, common.clone(), None);
            }
        }
        let w = self.weapon;
        let state = &w.params["HymnOfTheMaelstrom"];
        if w.name == "HymnOfTheMaelstrom"
            && state["on_field"] != false
            && state["stacks"].as_f64().is_some_and(|n| n > 0.)
        {
            let mut params = common;
            params["refine"] = json!(w.refine);
            params["stacks"] = state["stacks"].clone();
            params["boosted"] = json!(state["boosted"] == true);
            self.emit("VodyanitsaSignature", params, None);
        }
    }

    fn mitya(&mut self) {
        let c = self.character;
        let p = &c.params["Mitya"];
        let stage = if c.talent2() {
            4
        } else if c.talent1() {
            1
        } else {
            0
        };
        self.named("MityaSupport",json!({
            "em":self.panel[ReactionMastery], "constellation":c.constellation, "ascension":stage,
            "core_mode":p["core_mode"], "beacons":p["beacons"],
            "polestar":p["polestar"] != false, "recipient_on_field":self.front
        }));
    }

    fn valeriy(&mut self) {
        let c = self.character;
        let p = &c.params["Valeriy"];
        if p["directive"] == true {
            self.named(
                "ValeriyDirective",
                json!({
                    "atk":self.panel[ATK],"talent_level":c.skill1 + 1,"ascended":c.talent2(),
                    "momentum":p["momentum"],
                    "radiance":p["radiance"] != false,"recipient_on_field":self.front,"active":true
                }),
            );
        }
        if c.constellation >= 2 && p["c2_active"] == true {
            self.named("ValeriyC2", json!({"active":true}));
        }
        if c.constellation >= 6 && p["c6_active"] == true {
            self.named("ValeriyC6", json!({"active":true}));
        }
    }
}

// Older number controls saved strings. An invalid count must still fail the
// same integer/range check as a number from the current preset editor.
fn setting(value: &Value, absent: f64) -> f64 {
    match value {
        Value::Null => absent,
        Value::String(s) if s.trim().is_empty() => 0.,
        Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
        Value::Bool(v) => u8::from(*v) as f64,
        _ => value.as_f64().unwrap_or(f64::NAN),
    }
}

pub(super) fn generate<'a>(
    id: &'a str,
    input: &'a Input,
    panel: &'a Panel,
    triggers: &'a Value,
    stellar: bool,
    grant: Grant,
    secret_arts_recipient: bool,
) -> Result<Vec<Effect<'a>>, String> {
    let mut source = Donor {
        id,
        character: &input.character,
        weapon: &input.weapon,
        panel,
        triggers,
        front: triggers["recipientOnField"] != false,
        effects: Vec::new(),
    };
    source.equipment(grant, secret_arts_recipient)?;
    match input.character.name.as_str() {
        "Vodyanitsa" => source.vodyanitsa(stellar),
        "Vesna" => source.vesna(),
        "Odette" => source.odette()?,
        "Qiqi" => source.qiqi(),
        "Sandrone" => source.sandrone(),
        "Mitya" => source.mitya(),
        "Valeriy" => source.valeriy(),
        name => return Err(crate::Failure::unsupported("character.name", name).to_string()),
    }
    Ok(source.effects)
}
