#[rustfmt::skip]
mod fields;
pub(crate) mod axis;
mod sets;
mod weapons;

pub(crate) use sets::Equipped;

use crate::{
    catalog,
    input::Input,
    panel::{
        affix, Panel, Piece,
        Stat::{self, *},
    },
    Failure, Result,
};

/// Includes invariant effects only. Build-dependent conversions must be
/// applied after the artifact and set contributions in equip().
pub struct Loadout {
    base: Panel,
    sets: sets::Sets,
    weapon: weapons::Passive,
    role_conversion: Option<crate::characters::Conversion>,
    conversion: Option<crate::branches::Conversion>,
}

impl Loadout {
    /// Actions can resolve target-dependent effects at the actual hit.
    /// Keep the equipment inputs intact for the single-character views.
    pub(crate) fn prepare_team(input: &Input, hydro_resonance: bool) -> Result<Self> {
        let mut loadout = Self::prepare_inner(input, false, true)?;
        loadout.sets.team = true;
        loadout.weapon.defer_royal();
        if hydro_resonance {
            // HP conversions (e.g. Jade Cutter) read the party's actual HP.
            loadout.base.add("Hydro resonance", HPPercentage, 0.25);
        }
        Ok(loadout)
    }

    /// Fixed sets and nonnegative base stats make the seven displayed
    /// search attributes monotone in every artifact roll. For conversions
    /// we only use the exact panel and never assume this property.
    pub(crate) fn supports_panel_bounds(&self) -> bool {
        self.role_conversion.is_none()
            && self.conversion.is_none()
            && self.weapon.is_static()
            && [HPBase, ATKBase, DEFBase]
                .iter()
                .all(|&s| self.base[s] >= 0.)
    }

    pub fn prepare(input: &Input, trace: bool) -> Result<Self> {
        Self::prepare_inner(input, trace, false)
    }
    fn prepare_inner(input: &Input, trace: bool, team: bool) -> Result<Self> {
        input.validate()?;
        let c = &input.character;
        let w = &input.weapon;
        let role = catalog::character(&c.name, c.level, c.ascend)
            .ok_or_else(|| Failure::unsupported("character.name", &c.name))?;
        let lookup = if catalog::uses_extension(&c.name) {
            catalog::extension_weapon
        } else {
            catalog::weapon
        };
        let mut weapon = lookup(&w.name, w.level, w.ascend)
            .ok_or_else(|| Failure::unsupported("weapon.name", &w.name))?;
        if team
            && catalog::uses_extension(&c.name)
            && matches!(w.name.as_str(), "ClashOfKings" | "EchoesOfTheHeart")
        {
            // These action bindings retain the four-decimal secondary series
            // from weapons-limited-71.json, including the pre-Lv5 bucket.
            const VALUES: [f64; 19] = [
                0.06, 0.0697, 0.0818, 0.0939, 0.106, 0.1181, 0.1303, 0.1424, 0.1545, 0.1666,
                0.1787, 0.1909, 0.203, 0.2151, 0.2272, 0.2393, 0.2514, 0.2635, 0.2756,
            ];
            if let Some((_, value)) = &mut weapon.extra {
                *value = VALUES[usize::from(w.level / 5)];
            }
        }
        if role.weapon != weapon.kind {
            return Err(Failure::new(
                "input",
                "weapon.name",
                format!("{} needs {}", c.name, role.weapon),
            ));
        }
        let mut p = Panel::new(trace);
        for (key, value) in [(ATKBase, role.atk), (HPBase, role.hp), (DEFBase, role.def)] {
            p.add(&c.name, key, value);
        }
        p.add(&w.name, ATKBase, weapon.atk);
        for (source, extra) in [(&c.name, role.extra), (&w.name, weapon.extra)] {
            if let Some((key, value)) = extra {
                p.add(source, affix(&key)?, value);
            }
        }
        crate::characters::passives(c, &mut p)?;
        let passive = if team && axis::timed(&w.name, &weapon.kind) {
            weapons::Passive::timed()
        } else {
            weapons::Passive::prepare(w, &weapon.kind, &c.name, role.element, &mut p)?
        };
        crate::buffs::apply(input, &mut p)?;
        let melee = matches!(weapon.kind.as_str(), "Sword" | "Claymore" | "Polearm");
        Ok(Self {
            base: p,
            weapon: passive,
            sets: sets::Sets::prepare(input.artifact_config.as_ref(), melee, role.element)?,
            role_conversion: crate::characters::conversion(c)?,
            conversion: crate::branches::conversion(c)?,
        })
    }

    pub fn equip(&self, pieces: &[&Piece], extra: Option<(Stat, f64)>) -> Result<Panel> {
        let mut panel = self.base.clone();
        panel.add_rolls(pieces);
        let mut emblem = false;
        for (i, a) in pieces.iter().enumerate() {
            if pieces[..i].iter().any(|b| b.set == a.set) {
                continue;
            }
            let count = pieces[i..].iter().filter(|b| b.set == a.set).count();
            emblem |= self.sets.apply(&mut panel, a, count)?;
        }
        if let Some((key, value)) = extra {
            panel.add("gain", key, value);
        }
        panel.finish()?;
        self.weapon.apply(&mut panel)?;
        if let Some(conversion) = &self.role_conversion {
            conversion.apply(&mut panel);
            panel.finish()?;
        }
        if let Some(conversion) = &self.conversion {
            conversion.apply(&mut panel);
            panel.finish()?;
        }
        if emblem {
            panel.add(
                "EmblemOfSeveredFate",
                BonusElementalBurst,
                (0.25 * panel[Recharge]).min(0.75),
            );
        }
        Ok(panel)
    }
}
