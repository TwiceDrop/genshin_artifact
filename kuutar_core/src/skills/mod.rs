//! Multi-stat skills. Bind character state and talent levels once. Resolve
//! every term involving ATK, HP, DEF or EM against the candidate's own panel.
mod anemo;
mod bounds;
mod charged;
mod cryo;
mod dendro;
mod electro;
mod geo;
mod hydro;
pub(crate) mod lunar;
mod ordinary;
mod pyro;
mod tables;
mod traveler;

pub(crate) fn attack_ratio(c: &crate::input::Character, token: &str) -> crate::Result<f64> {
    let data = tables::book(&c.name)?;
    Ok(data.row(data.index(token)?)?.atk_ratio.at(c))
}
use crate::{
    characters::SkillDef,
    error::finite,
    hit::{Adjustment, Branch, Hit},
    input::{Character, Input, Skill},
    panel::{
        elements, Panel,
        Stat::{self, *},
    },
    special::{direct_damage_with_base_addend, Damage, DirectKind, Modifiers},
    timeline::Element::{self, *},
    Failure, Result,
};
use serde_json::{json, Value};
use tables::{book, Fields, Row};

pub fn index(name: &str, token: &str) -> Result<usize> {
    book(name)?.index(token)
}

pub(crate) fn direct_branches(name: &str, index: usize) -> Result<&'static [String]> {
    Ok(&book(name)?.row(index)?.direct)
}

pub(crate) fn moonbloom_ratios(c: &Character, index: usize) -> Result<(f64, f64, f64)> {
    let ratio = book(&c.name)?.row(index)?.direct_moonbloom_ratio.at(c);
    let (c1, veil) = if c.name == "Nefer" {
        charged::nefer_bonuses(&State::new(c)?)
    } else {
        (0., 0.)
    };
    Ok((ratio, c1, veil))
}

struct State<'a> {
    c: &'a Character,
    params: Fields<'a>,
    element: Element,
}

impl<'a> State<'a> {
    fn new(c: &'a Character) -> Result<Self> {
        let data = book(&c.name)?;
        Ok(Self {
            c,
            params: Fields::read(&c.name, &c.params, &data.params, "character.params")?,
            element: data.element,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Scale {
    stat: Stat,
    ratio: f64,
    intercept: f64,
    offset: f64,
    min: f64,
    max: f64,
    per_thousand: bool,
    exclude_secondary: bool,
}

impl Scale {
    fn from(stat: Stat, ratio: f64) -> Self {
        Self {
            stat,
            ratio,
            intercept: 0.,
            offset: 0.,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            per_thousand: false,
            exclude_secondary: false,
        }
    }
    fn convertible_atk(ratio: f64) -> Self {
        Self {
            exclude_secondary: true,
            ..Self::from(ATK, ratio)
        }
    }
    fn plus(mut self, amount: f64) -> Self {
        self.intercept = amount;
        self
    }
    fn thousands(mut self) -> Self {
        self.per_thousand = true;
        self
    }
    fn cap(mut self, cap: f64) -> Self {
        self.max = cap;
        self
    }
    fn above(mut self, amount: f64) -> Self {
        self.offset = amount;
        self.min = 0.;
        self
    }

    // These simple scales only use multiplication by [0,1], optional
    // division by 1000 and floor, and a clamp. Every step preserves order.
    fn monotone_for_damage(&self) -> bool {
        matches!(
            self.stat,
            HP | ATK | DEF | ReactionMastery | ElementalMastery | Recharge
        ) && !self.exclude_secondary
            && self.offset == 0.
            && self.intercept == 0.
            && (0.0..=1.0).contains(&self.ratio)
            && self.min <= self.max
            && self.min <= f64::MAX
            && self.max >= -f64::MAX
    }

    fn value(&self, p: &Panel) -> f64 {
        let secondary = if self.exclude_secondary {
            p[ATKFromSecondaryConversion]
        } else {
            0.
        };
        let value = p[self.stat] - secondary - self.offset;
        let units = if self.per_thousand {
            (value / 1000.).floor()
        } else {
            value
        };
        (units * self.ratio + self.intercept).clamp(self.min, self.max)
    }
}

pub struct Conversion {
    role: String,
    changes: Vec<(Stat, Scale)>,
}

impl Conversion {
    pub(crate) fn damage_inputs(&self) -> impl Iterator<Item = Stat> + '_ {
        self.changes
            .iter()
            .filter(|(_, scale)| scale.ratio > 0.)
            .map(|(_, scale)| scale.stat)
    }

    pub(crate) fn monotone_for_damage(&self) -> bool {
        self.changes.iter().all(|(key, scale)| {
            matches!(
                key,
                EnhanceMoonelectroBase
                    | EnhanceMoonbloomBase
                    | EnhanceMoonCrystallizeBase
                    | ATKFixed
                    | DEFFixed
                    | ElementalMastery
            ) && scale.monotone_for_damage()
        })
    }
    fn add(&mut self, stat: Stat, amount: Scale) {
        self.changes.push((stat, amount));
    }
    pub fn apply(&self, p: &mut Panel) {
        for (key, term) in &self.changes {
            p.add(&self.role, *key, term.value(p));
        }
    }
}

pub fn conversion(c: &Character) -> Result<Option<Conversion>> {
    if is_basic(&c.name) || crate::branches::supports(&c.name) {
        return Ok(None);
    }
    let state = State::new(c)?;
    let mut conv = Conversion {
        role: c.name.clone(),
        changes: Vec::new(),
    };
    if c.name.starts_with("Aether") || c.name.starts_with("Lumine") {
        traveler::conversion(&state, &mut conv);
    }
    lunar::conversion(&state, &mut conv);
    charged::conversion(&state, &mut conv);
    if state.element == Hydro {
        hydro::conversion(&state, &mut conv);
    }
    if state.element == Anemo {
        anemo::conversion(&state, &mut conv);
    }
    if state.element == Pyro {
        pyro::conversion(&state, &mut conv);
    }
    if state.element == Dendro {
        dendro::conversion(&state, &mut conv);
    }
    ordinary::conversion(&state, &mut conv);
    Ok((!conv.changes.is_empty()).then_some(conv))
}

pub fn is_basic(name: &str) -> bool {
    matches!(
        name,
        "Amber" | "Citlali" | "Kaeya" | "Mavuika" | "Xiangling"
    )
}

pub fn passives(c: &Character, p: &mut Panel) -> Result<()> {
    let state = State::new(c)?;
    if c.name.starts_with("Aether") || c.name.starts_with("Lumine") {
        traveler::passives(&state, p);
    }
    lunar::passives(&state, p)?;
    charged::passives(&state, p)?;
    if state.element == Cryo {
        cryo::passives(&state, p);
    }
    if state.element == Hydro {
        hydro::passives(&state, p);
    }
    if state.element == Anemo {
        anemo::passives(&state, p);
    }
    if state.element == Pyro {
        pyro::passives(&state, p);
    }
    if state.element == Electro {
        electro::passives(&state, p);
    }
    if state.element == Dendro {
        dendro::passives(&state, p);
    }
    if state.element == Geo {
        geo::passives(&state, p);
    }
    ordinary::passives(&state, p)?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
enum Shift {
    Flat(Scale),
    Bonus(Scale),
    Crit(Scale),
    HealingToHp,
    CappedHpToAtk { ratio: f64, base_cap: f64 },
    AttackRatio(Scale),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prepared {
    pub name: &'static str,
    pub kind: &'static str,
    pub element: Element,
    hit: Hit,
    index: usize,
    hp: f64,
    def: f64,
    amount: f64,
    adj: Adjustment,
    shifts: Vec<Shift>,
    direct: Option<DirectKind>,
    lunar_bonus: f64,
    elevation: f64,
    direct_flat: f64,
}

pub fn prepare(
    input: &Input,
    skill: &Skill,
    branch: &str,
    infusion: Option<Element>,
) -> Result<Prepared> {
    let c = &input.character;
    let data = book(&c.name)?;
    let row = data.row(skill.index)?;
    let opt = Fields::read(&c.name, &skill.config, &data.options, "skill.config")?;
    let state = State::new(c)?;
    let direct = match branch {
        "direct_moonelectro" => Some(DirectKind::LunarCharged),
        "direct_moonbloom" => Some(DirectKind::LunarBloom),
        "direct_mooncrystallize" => Some(DirectKind::LunarCrystallize),
        "direct_stellarconduct" => Some(DirectKind::StellarConduct { coefficient: 1. }),
        _ => None,
    };
    if direct.is_some() && !row.direct.iter().any(|b| b == branch)
        || row.kind != "damage" && branch != "normal"
    {
        return Err(Failure::unsupported(
            "skill.reaction",
            format!("{}.{branch}", row.name),
        ));
    }
    let def = SkillDef {
        name: &row.name,
        element: row.element,
        category: row.category,
        atk: row.atk_ratio.at(c),
        em: row.em_ratio.at(c),
        fixed: row.extra_damage.at(c),
        shield: row.kind == "shield",
    };
    let mut h = Prepared {
        name: &row.name,
        index: row.index,
        kind: &row.kind,
        element: row.element,
        hit: Hit::prepare(input, def, Branch::Normal)?,
        hp: row.hp_ratio.at(c),
        def: row.def_ratio.at(c),
        amount: 1.,
        adj: Adjustment::default(),
        shifts: vec![],
        direct,
        lunar_bonus: 0.,
        elevation: 0.,
        direct_flat: 0.,
    };
    if direct.is_some() {
        h.kind = "direct";
        let ratio = match direct.unwrap() {
            DirectKind::LunarCrystallize => row.direct_mooncrystallize_ratio.at(c),
            DirectKind::LunarCharged => row.direct_moonelectro_ratio.at(c),
            DirectKind::LunarBloom => row.direct_moonbloom_ratio.at(c),
            DirectKind::StellarConduct { .. } => row.direct_stellarconduct_ratio.at(c),
            _ => unreachable!(),
        };
        h.hit.def.atk = 0.;
        h.hit.def.em = 0.;
        h.hp = 0.;
        h.def = 0.;
        match c.name.as_str() {
            "Zibai" | "Linnea" => h.def = ratio,
            "Columbina" => h.hp = ratio,
            "Nefer" => h.hit.def.em = ratio,
            _ => h.hit.def.atk = ratio,
        }
    }
    lunar::skill(&state, &opt, &mut h)?;
    if state.element == Cryo {
        cryo::skill(&state, &opt, &mut h);
    }
    if state.element == Hydro {
        hydro::skill(&state, &opt, &mut h);
    }
    if state.element == Anemo {
        anemo::skill(&state, &opt, &mut h);
    }
    if state.element == Pyro {
        pyro::skill(&state, &opt, &mut h);
    }
    if state.element == Electro {
        electro::skill(&state, &opt, &mut h);
    }
    if state.element == Dendro {
        dendro::skill(&state, &opt, &mut h);
    }
    if state.element == Geo {
        geo::skill(&state, &opt, &mut h);
    }
    if c.name.starts_with("Aether") || c.name.starts_with("Lumine") {
        traveler::skill(&state, &mut h);
    }
    if c.name.starts_with("Manekina") && h.index < 9 && !opt.flag("e_infusion") {
        h.element = Physical;
    }
    ordinary::skill(&state, &opt, row, &mut h)?;
    charged::skill(&state, &opt, input, &mut h)?;
    h.hit.def.element = h.element;
    if h.kind == "damage" && c.name != "Illuga" {
        h.hit.def.infuse(infusion);
        h.element = h.hit.def.element;
    }
    let reaction = if direct.is_some() {
        Branch::Normal
    } else {
        Branch::parse(branch)?
    };
    h.hit = Hit::prepare(input, h.hit.def, reaction)?;
    Ok(h)
}

/// The two independent inputs left after binding a group of ordinary hits.
pub(crate) struct SharedHit {
    atk_ratio: f64,
    label: &'static str,
}

impl Prepared {
    pub(crate) fn ordinary_parts(&self, p: &Panel) -> (Hit, Adjustment, f64) {
        (self.hit, self.terms(p).0, 0.)
    }

    /// Talent coefficients after binding the actual segment and its share.
    pub(crate) fn team_ratios(&self) -> [f64; 4] {
        [self.hit.def.atk, self.hp, self.def, self.hit.def.em]
    }

    #[inline]
    fn terms(&self, p: &Panel) -> (Adjustment, f64) {
        let mut adj = self.adj;
        adj.scaling += self.hp * p[HP] + self.def * p[DEF];
        for term in &self.shifts {
            match term {
                Shift::Flat(v) => adj.flat += v.value(p),
                Shift::Bonus(v) => adj.bonus += v.value(p),
                Shift::Crit(v) => adj.critical_rate += v.value(p),
                Shift::HealingToHp => adj.scaling += p[HP] * p[HealingBonus] * 0.15,
                Shift::CappedHpToAtk { ratio, base_cap } => {
                    adj.scaling += self.hit.def.atk * (p[HP] * ratio).min(p[ATKBase] * base_cap)
                }
                Shift::AttackRatio(v) => adj.scaling += p[ATK] * v.value(p),
            }
        }
        (adj, self.hit.scaling(p, self.hit.def.atk, adj.scaling))
    }

    /// Only a hint for choosing a split. Include possible Echoes and Emblem
    /// bonuses even when this particular inventory has not equipped them.
    pub(crate) fn damage_inputs(&self, add: &mut impl FnMut(Stat)) {
        let d = self.hit.def;
        if d.atk > 0. || (self.direct.is_none() && d.category == BonusNormalAttack) {
            add(ATK);
        }
        if self.hp > 0. {
            add(HP);
        }
        if self.def > 0. {
            add(DEF);
        }
        if d.em > 0. || self.direct.is_some() || self.hit.branch != Branch::Normal {
            add(ElementalMastery);
        }
        if self.kind == "heal" {
            add(HealingBonus);
        } else if self.kind == "damage" {
            add(elements(self.element).0);
            if d.category == BonusElementalBurst {
                add(Recharge);
            }
        }
        for shift in &self.shifts {
            match shift {
                Shift::Bonus(s) | Shift::Flat(s) | Shift::Crit(s) if s.ratio != 0. => add(s.stat),
                Shift::HealingToHp => {
                    add(HP);
                    add(HealingBonus);
                }
                Shift::CappedHpToAtk { .. } => add(HP),
                Shift::AttackRatio(s) => {
                    add(ATK);
                    add(s.stat);
                }
                _ => {}
            }
        }
    }

    pub(crate) fn supports_damage_bound(&self) -> bool {
        matches!(
            (self.kind, self.direct),
            ("damage", None)
                | (
                    "direct",
                    Some(
                        DirectKind::LunarCharged
                            | DirectKind::LunarBloom
                            | DirectKind::LunarCrystallize
                    )
                )
        ) && self.hit.branch == Branch::Normal
            && self.shifts.iter().all(|shift| match shift {
                Shift::Bonus(s) | Shift::Flat(s) => s.monotone_for_damage(),
                _ => false,
            })
            && self.hit.def.atk >= 0.
            && self.hit.def.em >= 0.
            && self.hp >= 0.
            && self.def >= 0.
    }

    pub(crate) fn damage_upper(&self, p: &Panel) -> Result<Damage> {
        let Some(kind) = self.direct else {
            return self.calculate(p);
        };
        let (adj, scale) = self.terms(p);
        let (kind, stats, resistance) = self.direct_terms(p, kind, adj);
        let damage = direct_damage_with_base_addend(
            kind, scale, 0., stats.mastery_ceiling(), resistance, 1. + p[FinalDamageMultiplier],
        );
        for v in [damage.expectation, damage.non_critical, damage.critical] {
            finite("hit", self.name, v)?;
        }
        Ok(damage)
    }

    /// Confirm the signs of all factors at the lower endpoint. The loadout
    /// certificate fixes resistance, defense and each independent multiplier.
    pub(crate) fn nonnegative_at(&self, p: &Panel) -> bool {
        if let Some(kind) = self.direct {
            let (adj, scale) = self.terms(p);
            let (_, m, res) = self.direct_terms(p, kind, adj);
            return scale >= 0.
                && m.mastery >= 0.
                && m.critical_damage >= 0.
                && m.base_bonus >= -1.
                && m.reaction_bonus >= -1.
                && m.multiplier >= 0.
                && m.flat >= 0.
                && m.elevation >= -1.
                && crate::reaction::resistance(res) >= 0.
                && self.calculate(p).is_ok();
        }
        self.hit.factors(p, self.terms(p).0).is_ok_and(|d| {
            d.scaling >= 0.
                && d.multiplier >= 0.
                && d.fixed >= 0.
                && d.final_multiplier >= 0.
                && d.bonus >= -1.
                && d.defense >= 0.
                && d.resistance >= 0.
                && d.critical_damage >= 0.
                && d.damage(false, self.name).is_ok()
        })
    }

    pub(crate) fn shared_hit(&self, first: &Self) -> Option<SharedHit> {
        if self.kind != "damage"
            || self.direct.is_some()
            || !self.shifts.is_empty()
            || self.hit.def.category == BonusPlungingAttack
            // These values feed the shared scaling term. PartialEq alone
            // would treat the two signs of floating-point zero as equal.
            || self.hp.to_bits() != first.hp.to_bits()
            || self.def.to_bits() != first.def.to_bits()
            || self.hit.def.em.to_bits() != first.hit.def.em.to_bits()
            || self.adj.scaling.to_bits() != first.adj.scaling.to_bits()
        {
            return None;
        }
        // Only the name, index and ATK multiplier may differ. Plunges read
        // the name in Hit::factors, and shifts may read the multiplier.
        let mut same = self.clone();
        same.name = first.name;
        same.index = first.index;
        same.hit.def.name = first.hit.def.name;
        same.hit.def.atk = first.hit.def.atk;
        (same == *first).then_some(SharedHit {
            atk_ratio: self.hit.def.atk,
            label: self.name,
        })
    }

    #[inline]
    pub(crate) fn calculate_group(
        &self,
        p: &Panel,
        rest: &[SharedHit],
        out: &mut Vec<Damage>,
    ) -> Result<()> {
        // Preserve the normal hit's floating-point order: each skill computes
        // its own scaling, then adds the same category contribution.
        let adj = self.terms(p).0;
        let (mut common, bonus) = self.hit.factors_and_bonus(p, adj)?;
        out.push(common.damage(false, self.name)?);
        for next in rest {
            common.scaling = self.hit.scaling(p, next.atk_ratio, adj.scaling) + bonus;
            out.push(common.damage(false, next.label)?);
        }
        Ok(())
    }

    fn direct_terms(
        &self,
        p: &Panel,
        kind: DirectKind,
        adj: Adjustment,
    ) -> (DirectKind, Modifiers, f64) {
        let (kind, mods) = self.special_modifiers(kind, p, adj);
        let res =
            self.hit.target_res - p[ResMinusBase] - p[elements(self.element).1] - adj.res_minus;
        (kind, mods, res)
    }

    #[cfg(feature = "numeric")]
    pub(crate) fn factors(&self, p: &Panel) -> Result<crate::numeric::Factors> {
        use crate::numeric::Factors;
        let (adj, base) = self.terms(p);
        if let Some(kind) = self.direct {
            let (kind, stats, resistance) = self.direct_terms(p, kind, adj);
            Ok(Factors::Special {
                base,
                coefficient: kind.coefficient(),
                addend: 0.,
                stats,
                resistance,
            })
        } else if matches!(self.kind, "heal" | "shield") {
            Err(Failure::unsupported("numeric.hit", self.name))
        } else {
            Ok(Factors::Ordinary(self.hit.factors(p, adj)?))
        }
    }

    #[inline]
    fn compute(&self, p: &Panel, detail: Option<&mut Value>) -> Result<Damage> {
        let (adj, scale) = self.terms(p);
        let def = self.hit.def;
        let damage = if let Some(kind) = self.direct {
            let (kind, mods, res) = self.direct_terms(p, kind, adj);
            if let Some(trace) = detail {
                let ratio = match kind {
                    DirectKind::LunarCrystallize if self.hp == 0. => self.def,
                    DirectKind::LunarBloom if self.hp == 0. => def.em,
                    _ if self.hp != 0. => self.hp,
                    _ => def.atk,
                };
                *trace = json!({
                    "scaling":scale, "modifiers":mods, "target_resistance":res,
                    "final_multiplier":1. + p[FinalDamageMultiplier],
                    "ratio":ratio, "coefficient":kind.coefficient(),
                    "skill_flat":adj.flat + self.direct_flat,
                    "skill_bonus":self.lunar_bonus, "skill_elevation":self.elevation,
                    "skill_cr":adj.critical_rate, "skill_cd":adj.critical_damage,
                    "extra_em_ratio":if matches!(kind, DirectKind::StellarConduct { .. }) { def.em } else { 0. },
                });
            }
            direct_damage_with_base_addend(kind, scale, 0., mods, res, 1. + p[FinalDamageMultiplier])
        } else if self.kind == "heal" || self.kind == "shield" {
            let shield = self.kind == "shield";
            let bonus = if shield {
                p[ShieldStrength]
            } else {
                p[HealingBonus] + p[TargetIncomingHealingBonus]
            };
            let amount = (scale + def.fixed + adj.flat) * (1. + bonus) * self.amount;
            if let Some(trace) = detail {
                *trace = json!({"scaling":scale,"fixed":def.fixed+adj.flat,"bonus":bonus,"multiplier":self.amount});
            }
            let shown = if shield { 0. } else { amount };
            Damage {
                non_critical: shown,
                critical: shown,
                expectation: amount,
            }
        } else {
            let (d, v) = self.hit.evaluate_adjusted(p, adj)?;
            if let Some(trace) = detail {
                *trace = json!(v);
            }
            d
        };
        for v in [damage.expectation, damage.non_critical, damage.critical] {
            finite("hit", self.name, v)?;
        }
        Ok(damage)
    }
    #[inline]
    pub fn calculate(&self, p: &Panel) -> Result<Damage> {
        self.compute(p, None)
    }
    pub fn evaluate(&self, p: &Panel) -> Result<(Damage, Value)> {
        let mut detail = Value::Null;
        let damage = self.compute(p, Some(&mut detail))?;
        Ok((damage, detail))
    }

    /// Bind the resolved contact after infusion and before checking its
    /// reaction. Split only the talent, leaving on-hit panel effects intact.
    pub(crate) fn for_team(
        &mut self,
        input: &Input,
        element: Element,
        branch: &str,
        atk: Option<f64>,
        hp_bonus: f64,
        share: f64,
    ) -> Result<()> {
        let mut def = self.hit.def;
        self.element = element;
        def.element = element;
        def.atk = atk.unwrap_or(def.atk) * share;
        def.em *= share;
        def.fixed *= share;
        self.hp = (self.hp + hp_bonus) * share;
        self.def *= share;
        let branch = if self.direct.is_some() {
            Branch::Normal
        } else {
            Branch::parse(branch)?
        };
        self.hit = Hit::prepare(input, def, branch)?;
        Ok(())
    }

    fn special_modifiers(
        &self,
        mut kind: DirectKind,
        p: &Panel,
        adj: Adjustment,
    ) -> (DirectKind, Modifiers) {
        let (cr, cd) = p.attack_crit(self.element);
        let mut mods = Modifiers {
            mastery: p[ReactionMastery],
            base_bonus: 0.,
            reaction_bonus: self.lunar_bonus + p[EnhanceMoonReaction],
            multiplier: 1. + p[MoonReactionDamageMultiplier],
            flat: adj.flat + self.direct_flat + p[ExtraDmgMoonReaction],
            elevation: self.elevation,
            critical_rate: cr + adj.critical_rate + p[CriticalMoonReaction],
            critical_damage: cd + adj.critical_damage + p[CriticalDamageMoonReaction],
        };
        match kind {
            DirectKind::LunarCharged => {
                mods.base_bonus = p[EnhanceMoonelectroBase];
                mods.reaction_bonus += p[EnhanceMoonelectro];
                mods.elevation += p[ElevateMoonelectro];
                mods.critical_rate += p[CriticalMoonelectro];
                mods.critical_damage += p[CriticalDamageMoonelectro];
            }
            DirectKind::LunarBloom => {
                mods.base_bonus = p[EnhanceMoonbloomBase];
                mods.reaction_bonus += p[EnhanceMoonbloom];
                mods.elevation += p[ElevateMoonbloom];
                mods.flat += p[ExtraDmgMoonbloom];
                mods.critical_rate += p[CriticalMoonbloom];
                mods.critical_damage += p[CriticalDamageMoonbloom];
            }
            DirectKind::LunarCrystallize => {
                mods.base_bonus = p[EnhanceMoonCrystallizeBase];
                mods.reaction_bonus += p[EnhanceMoonCrystallize];
                mods.elevation += p[ElevateMoonCrystallize];
                mods.flat += p[ExtraDmgDirectMoonCrystallize] + p[ExtraDmgMoonCrystallize];
            }
            DirectKind::StellarConduct { .. } => {
                kind = DirectKind::StellarConduct {
                    coefficient: 1. + p[StellarConductBaseMultiplier],
                };
                let (flat, cdmg) = if self.element == Cryo {
                    (StellarConductFlatCryo, StellarConductCritDamageCryo)
                } else {
                    (StellarConductFlatElectro, StellarConductCritDamageElectro)
                };
                mods = Modifiers {
                    mastery: p[ReactionMastery],
                    base_bonus: p[StellarConductBaseBonus],
                    reaction_bonus: p[EnhanceStellarSuperconduct] + self.lunar_bonus,
                    multiplier: 1. + p[StellarConductIndependentBaseMultiplier],
                    flat: p[StellarConductFlat] + p[flat] + adj.flat,
                    elevation: p[StellarConductElevation] + self.elevation,
                    critical_rate: cr + p[StellarConductCritRate] + adj.critical_rate,
                    critical_damage: cd
                        + p[StellarConductCritDamage]
                        + p[cdmg]
                        + adj.critical_damage,
                };
            }
            DirectKind::StellarSwirl { .. } => unreachable!(),
        }
        (kind, mods)
    }
}
