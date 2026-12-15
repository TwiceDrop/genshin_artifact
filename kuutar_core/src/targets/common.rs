use super::*;
use crate::{
    characters::SkillDef,
    hit::{Adjustment, Branch, Hit},
    panel::{
        elements, Panel,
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
    fn adjustment(&self, p: &Panel) -> Adjustment {
        Adjustment {
            scaling: 3. * p[self.stat],
            ..Default::default()
        }
    }

    pub fn score(&self, p: &Panel) -> Result<f64> {
        let (d, _) = self.hit.evaluate_adjusted(p, self.adjustment(p))?;
        Ok(if self.critical {
            d.critical
        } else {
            d.expectation
        })
    }

    pub(crate) fn range(&self, lo: &Panel, hi: &Panel) -> Option<(f64, f64)> {
        let (low, high) =
            self.hit
                .damage_range(lo, hi, self.adjustment(lo), self.adjustment(hi))?;
        Some(if self.critical {
            (low.critical, high.critical)
        } else {
            (low.expectation, high.expectation)
        })
    }

    pub(crate) fn damage_inputs(&self, add: &mut impl FnMut(Stat)) {
        add(self.stat);
        add(elements(self.hit.def.element).0);
        add(CriticalDamage);
        if !self.critical {
            add(CriticalRate);
        }
        if self.hit.branch != Branch::Normal {
            add(ReactionMastery);
        }
        // A four-piece Echoes or Emblem bonus can add an extra dependency.
        match self.hit.def.category {
            BonusNormalAttack => add(ATK),
            BonusElementalBurst => add(Recharge),
            _ => {}
        }
    }
}
