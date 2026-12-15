use super::*;
use crate::{
    characters::SkillDef,
    hit::{Adjustment, Branch, Hit},
    panel::{
        Panel,
        Stat::{self, *},
    },
    timeline::Element::*,
};

/// The player-facing common damage targets are standardized 300% hits at
/// level 90. They use the selected category, scaling attribute and enemy.
pub(crate) struct Common {
    hit: Hit,
    stat: Stat,
    critical: bool,
}

impl Common {
    pub fn bind(input: &Input, goal: &Value) -> Result<Option<Self>> {
        if goal["use_dsl"] == true || !matches!(goal["kind"].as_str(), None | Some("default")) {
            return Ok(None);
        }
        let element = match goal["name"].as_str() {
            Some("PyroDamage") => Pyro,
            Some("CryoDamage") => Cryo,
            Some("HydroDamage") => Hydro,
            Some("ElectroDamage") => Electro,
            Some("AnemoDamage") => Anemo,
            Some("DendroDamage") => Dendro,
            Some("GeoDamage") => Geo,
            Some("PhysicalDamage") => Physical,
            Some("MaxMelt" | "ExpectMelt" | "MaxVaporize" | "ExpectVaporize") => Pyro,
            _ => return Ok(None),
        };
        let (name, opts) = options(input, goal)?;
        let t = opts["t"] == 1;
        let (element, branch, critical) = match name {
            "MaxVaporize" | "ExpectVaporize" => (
                if t { Hydro } else { Pyro },
                Branch::Vaporize,
                name == "MaxVaporize",
            ),
            "MaxMelt" | "ExpectMelt" => {
                (if t { Cryo } else { Pyro }, Branch::Melt, name == "MaxMelt")
            }
            _ => (element, Branch::Normal, t),
        };
        let category = [
            BonusNormalAttack,
            BonusChargedAttack,
            BonusPlungingAttack,
            BonusElementalSkill,
            BonusElementalBurst,
        ][opts["skill"].as_u64().unwrap() as usize];
        let stat = [ATK, DEF, HP][opts["method"].as_u64().unwrap() as usize];
        let mut hit = Hit::prepare(
            input,
            SkillDef {
                name: "common",
                element,
                category,
                atk: 0.,
                em: 0.,
                fixed: 0.,
                shield: false,
            },
            branch,
        )?;
        hit.owner_level = 90.;
        Ok(Some(Self {
            hit,
            stat,
            critical,
        }))
    }
    pub fn score(&self, p: &Panel) -> Result<f64> {
        let (d, _) = self.hit.evaluate_adjusted(
            p,
            Adjustment {
                scaling: 3. * p[self.stat],
                ..Default::default()
            },
        )?;
        Ok(if self.critical {
            d.critical
        } else {
            d.expectation
        })
    }
}
