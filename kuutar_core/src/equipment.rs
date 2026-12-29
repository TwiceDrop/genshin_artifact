#[rustfmt::skip]
mod fields;
pub(crate) mod axis;
mod bounds;
mod sets;
mod weapons;

pub(crate) use sets::{Equipped, SetName};

pub(crate) fn torrents_bonus(refinement_factor: f64, upgraded: bool) -> f64 {
    refinement_factor * if upgraded { 0.4 } else { 0.2 }
}

use crate::{
    catalog,
    input::Input,
    panel::{
        affix, Panel, Piece, RollTotals,
        Stat::{self, *},
    },
    Failure, Result,
};

/// Includes invariant effects only. Build-dependent conversions must be
/// applied after the artifact and set contributions in equip().
pub struct Loadout {
    base: Panel,
    nahida_team_em: Option<f64>,
    sets: sets::Sets,
    weapon: weapons::Passive,
    role_conversion: Option<crate::characters::Conversion>,
    conversion: Option<crate::branches::Conversion>,
}

/// All slots except the last one are fixed for this row. Roll sums stay
/// unfinished, so adding the last piece preserves the order of additions.
pub(crate) struct EquipmentPrefix {
    rolls: RollTotals,
    sets: Option<sets::SetPrefix>,
}

impl EquipmentPrefix {
    pub(crate) fn new(pieces: &[&Piece], choices: usize) -> Self {
        let mut rolls = RollTotals::default();
        for &piece in pieces {
            rolls.add(piece);
        }
        // For short rows counting sets directly costs less than filling the table.
        let sets = if choices >= 8 {
            sets::SetPrefix::for_pieces(pieces)
        } else {
            None
        };
        Self { rolls, sets }
    }
}

/// A worker borrows the same loadout for its entire search. Only this
/// buffer may reuse an unchanged part of that loadout's panel.
pub(crate) struct SearchPanel<'a> {
    loadout: &'a Loadout,
    panel: Panel,
}

impl SearchPanel<'_> {
    pub(crate) fn equip(&mut self, pieces: &[&Piece], prefix: Option<&EquipmentPrefix>) -> Result<&Panel> {
        self.panel.next_build(&self.loadout.base);
        self.loadout.apply_equipment(&mut self.panel, pieces, None, prefix)?;
        Ok(&self.panel)
    }
}

impl Loadout {
    /// Actions can resolve target-dependent effects at the actual hit.
    /// Keep the equipment inputs intact for the single-character views.
    pub(crate) fn prepare_team(input: &Input, hydro_resonance: bool, trace: bool) -> Result<Self> {
        let mut loadout = Self::prepare_inner(input, trace, true)?;
        loadout.sets.team = true;
        loadout.weapon.defer_royal();
        if hydro_resonance {
            // HP conversions (e.g. Jade Cutter) read the party's actual HP.
            loadout.base.add("Hydro resonance", HPPercentage, 0.25);
        }
        Ok(loadout)
    }

    /// Static effects preserve the order of the displayed stats. This
    /// permits independent endpoint evaluation on the panel fast path.
    /// Conversions instead use both endpoints together in equip_bounds().
    pub(crate) fn supports_panel_bounds(&self) -> bool {
        self.role_conversion.is_none() && self.static_equipment_bounds()
    }

    // Static weapon and character bonuses can add another scaling stat.
    // The same keys are checked at the low endpoint after applying sets.
    pub(crate) const CATEGORY_RATIOS: [(Stat, Stat); 9] = [
        (ATKRatioNormalAttack, ATK),
        (ATKRatioChargedAttack, ATK),
        (ATKRatioPlungingAttack, ATK),
        (ATKRatioElementalSkill, ATK),
        (ATKRatioElementalBurst, ATK),
        (HPRatioNormalAttack, HP),
        (DEFRatioNormalAttack, DEF),
        (DEFRatioChargedAttack, DEF),
        (DEFRatioElementalSkill, DEF),
    ];

    pub(crate) fn conversion_inputs(&self) -> impl Iterator<Item = Stat> + '_ {
        let ratios = Self::CATEGORY_RATIOS
            .into_iter()
            .filter_map(|(key, stat)| (self.base[key] > 0.).then_some(stat));
        self.role_conversion
            .iter()
            .flat_map(|c| c.damage_inputs())
            .chain(self.weapon.conversion_inputs())
            .chain(self.conversion.iter().map(|c| c.input_stat()))
            .chain(ratios)
    }

    pub(crate) fn supports_damage_bounds(&self) -> bool {
        self.role_conversion
            .as_ref()
            .is_none_or(|c| c.monotone_for_damage())
            && self.static_equipment_bounds()
    }

    fn static_equipment_bounds(&self) -> bool {
        self.conversion.is_none() && self.weapon.is_static() && self.supports_roll_bounds()
    }

    fn bound_limit() -> f64 {
        // Reserve exponent space for two set multipliers, division by a
        // nonzero weight sum, base-stat scaling and the artifact envelope.
        f64::MAX.sqrt().sqrt().sqrt()
    }

    fn supports_roll_bounds(&self) -> bool {
        let limit = Self::bound_limit();
        self.base.within_magnitude(limit)
            && self.sets.within_magnitude(limit)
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
        let mut shared = crate::buffs::SharedSets::default();
        let passive = if team && axis::timed(&w.name, &weapon.kind) {
            weapons::Passive::timed()
        } else {
            weapons::Passive::prepare(w, &weapon.kind, &c.name, role.element, &mut p, &mut shared)?
        };
        let shared = crate::buffs::apply(input, &mut p, shared)?;
        let melee = matches!(weapon.kind.as_str(), "Sword" | "Claymore" | "Polearm");
        let mut sets = sets::Sets::prepare(input.artifact_config.as_ref(), melee, role.element)?;
        if !team {
            sets.shared = shared;
            sets.moon_override = crate::buffs::moon_override(input);
        }
        Ok(Self {
            base: p,
            // max_em alone remains a fixed snapshot in professional mode.
            nahida_team_em: input.buffs.iter()
                .find(|b| b.name == "NahidaTalent1" && crate::buffs::selected(b, &c.name))
                .filter(|b| b.config["NahidaTalent1"]["include_recipient_em"] == true)
                .and_then(|b| b.config["NahidaTalent1"]["max_em"].as_f64()),
            weapon: passive,
            sets,
            role_conversion: crate::characters::conversion(c)?,
            conversion: crate::branches::conversion(c)?,
        })
    }

    pub fn equip(&self, pieces: &[&Piece], extra: Option<(Stat, f64)>) -> Result<Panel> {
        let mut panel = self.base.clone();
        self.apply_equipment(&mut panel, pieces, extra, None)?;
        Ok(panel)
    }

    pub(crate) fn search_panel(&self) -> SearchPanel<'_> {
        SearchPanel { loadout: self, panel: self.base.clone() }
    }

    fn apply_rolls_and_sets(
        &self,
        panel: &mut Panel,
        pieces: &[&Piece],
        extra: Option<(Stat, f64)>,
        prefix: Option<&EquipmentPrefix>,
    ) -> Result<bool> {
        panel.add_rolls(&self.base, pieces, prefix.map(|p| &p.rolls));
        let emblem = self.sets.apply_last(panel, pieces, prefix.and_then(|p| p.sets.as_ref()))?;
        if let Some((key, value)) = extra {
            panel.add("gain", key, value);
        }
        if let Some(donor) = self.nahida_team_em {
            // The fixed donor share is already present. Top up only the difference
            // from convertible mastery, once per build (including interval endpoints).
            let best = panel[ElementalMastery].max(donor).min(1000.);
            let extra = (best - donor.min(1000.)) * 0.25;
            if extra > 0. {
                panel.add("NahidaTalent1", ElementalMasteryExtra, extra);
            }
        }
        panel.finish()?;
        Ok(emblem)
    }

    fn apply_equipment(
        &self,
        panel: &mut Panel,
        pieces: &[&Piece],
        extra: Option<(Stat, f64)>,
        prefix: Option<&EquipmentPrefix>,
    ) -> Result<()> {
        let emblem = self.apply_rolls_and_sets(panel, pieces, extra, prefix)?;
        self.weapon.apply(panel)?;
        if let Some(conversion) = &self.role_conversion {
            conversion.apply(panel);
            panel.finish()?;
        }
        if let Some(conversion) = &self.conversion {
            conversion.apply(panel);
            panel.finish()?;
        }
        if emblem {
            Self::apply_emblem(panel);
        }
        Ok(())
    }

    fn apply_emblem(panel: &mut Panel) {
        panel.add(
            "EmblemOfSeveredFate",
            BonusElementalBurst,
            (0.25 * panel[Recharge]).min(0.75),
        );
    }
}
