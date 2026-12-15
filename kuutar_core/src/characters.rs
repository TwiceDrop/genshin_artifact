use crate::{
    input::{Character, Config},
    panel::{
        Panel,
        Stat::{self, *},
    },
    timeline::Element,
    Result,
};

fn mavuika(c: &Character) -> Result<Config<'_>> {
    Config::read(
        &c.params,
        &c.name,
        "character.params",
        &[
            "talent1_rate",
            "talent2_rate",
            "fighting_spirit",
            "c1_rate",
            "c2_rate",
            "c2_def_minus_rate",
            "c6_def_minus_rate",
        ],
    )
}

pub fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let name = c.name.as_str();
    // The seven choices are independent of which Traveler element is active.
    if name.starts_with("Aether") || name.starts_with("Lumine") {
        for (element, stat, amount) in [
            (Element::Anemo, CriticalRate, 0.1),
            (Element::Geo, DEFPercentage, 0.2),
            (Element::Electro, Recharge, 0.2),
            (Element::Dendro, ElementalMastery, 60.),
            (Element::Hydro, HPPercentage, 0.2),
            (Element::Pyro, ATKPercentage, 0.2),
            (Element::Cryo, CriticalDamage, 0.2),
        ] {
            if c.resonated_elements.contains(&element) {
                p.add("Traveler.resonance", stat, amount);
            }
        }
    }
    if crate::branches::supports(name) {
        return crate::branches::passives(c, p);
    }
    let mut add = |stat, amount| p.add(name, stat, amount);
    match name {
        "Amber" => {
            let cfg = Config::read(&c.params, name, "character.params", &["c6_active"])?;
            if c.talent1() {
                add(CriticalElementalBurst, 0.1);
            }
            if c.constellation >= 6 && cfg.flag("c6_active")? {
                add(ATKPercentage, 0.15);
            }
        }
        "Citlali" => {
            let cfg = Config::read(
                &c.params,
                name,
                "character.params",
                &["talent1_rate", "c6_stack"],
            )?;
            if c.talent1() {
                let down =
                    cfg.number("talent1_rate")? * if c.constellation >= 2 { 0.4 } else { 0.2 };
                add(ResMinusPyro, down);
                add(ResMinusHydro, down);
            }
            if c.constellation >= 2 {
                add(ElementalMastery, 125.);
            }
            if c.constellation >= 6 {
                add(BonusBase, 0.025 * cfg.number("c6_stack")?);
            }
        }
        "Mavuika" => {
            let cfg = mavuika(c)?;
            if c.talent1() {
                add(ATKPercentage, 0.3 * cfg.number("talent1_rate")?);
            }
            if c.talent2() {
                let bonus = (0.002 * cfg.number("fighting_spirit")?).min(0.4);
                add(BonusBase, bonus * cfg.number("talent2_rate")?);
                if c.constellation >= 4 {
                    add(BonusBase, 0.1);
                }
            }
            if c.constellation >= 1 {
                add(ATKPercentage, 0.4 * cfg.number("c1_rate")?);
            }
            if c.constellation >= 2 {
                add(ATKBase, 200. * cfg.number("c2_rate")?);
                add(DefMinus, 0.2 * cfg.number("c2_def_minus_rate")?);
            }
            if c.constellation >= 6 {
                add(DefMinus, 0.2 * cfg.number("c6_def_minus_rate")?);
            }
        }
        "Kaeya" if c.params == "NoConfig" => (),
        "Xiangling" if c.params == "NoConfig" => (),
        _ => return crate::skills::passives(c, p),
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkillDef {
    pub name: &'static str,
    pub element: Element,
    pub category: Stat,
    pub atk: f64,
    pub em: f64,
    pub fixed: f64,
    pub shield: bool,
}

impl SkillDef {
    pub fn infuse(&mut self, infusion: Option<Element>) {
        if matches!(
            self.category,
            BonusNormalAttack | BonusChargedAttack | BonusPlungingAttack
        ) {
            if let Some(element) = infusion {
                self.element = element;
            }
        }
    }
}

pub use crate::skills::{conversion, index, Conversion};
