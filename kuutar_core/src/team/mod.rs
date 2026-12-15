//! A compiled rotation owns the resource history. Bind immutable skills once
//! per path, then evaluate the same contacts against each set of artifacts.
mod freeze;
mod glimmer;
mod health;
mod lunar;
mod preview;
mod resonance;
mod stellar;
pub(crate) mod trace;
mod wind;

pub use health::{Healing, Health};

use crate::{
    equipment::Loadout,
    error::finite,
    hit::Bound,
    input::{Input, Skill},
    panel::{pieces, Panel, Piece, Stat::*},
    rotation::{catalog, Compiled, EnergyGrant, HpDrain, Resource, Roll, Rotation, Segment},
    special::{Contributor, Damage, Impact, ImpactKind, SpecialKind},
    timeline::{Element, Event, EventKind, ManualReaction, Position, Priority, Time},
    Failure, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Team {
    pub rotation: Rotation,
    pub profiles: [Input; 4],
    pub initial_hp: Option<[f64; 4]>,
    #[serde(default)]
    pub damage_scope: DamageScope,
    #[serde(default)]
    pub enemy_is_slime: bool,
    #[serde(default = "narzissenkreuz_default")]
    pub narzissenkreuz_enabled: bool,
    #[serde(default)]
    pub weapon_conditions: serde_json::Value,
    pub widsith_mode: Option<[String; 4]>,
}

// The existing equipment rule enables the sword unless explicitly disabled.
fn narzissenkreuz_default() -> bool {
    true
}

/// The encounter always processes all targets, including their applications
/// and finite resources. Scoring just one enemy filters the output terms.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DamageScope {
    Single,
    #[default]
    All,
}

#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    pub event_id: String,
    pub active: usize,
    pub action: String,
    pub part: String,
    pub category: String,
    pub model: Option<String>,
    pub at: Position,
    pub snapshot: Option<Position>,
    pub index: Option<usize>,
    pub role: usize,
    pub target: usize,
    pub element: Element,
    pub damage: Damage,
    pub health: Health,
    #[serde(skip)]
    pub(crate) analysis: serde_json::Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub dps: f64,
    pub damage: f64,
    pub contributions: [f64; 4],
    pub critical: [f64; 4],
    pub non_critical: [f64; 4],
    pub duration: f64,
    pub rolls: Vec<Roll>,
    pub hits: Vec<Hit>,
    pub heals: Vec<Healing>,
    pub resources: Vec<Resource>,
    pub energy: Vec<EnergyGrant>,
    pub hp_drains: Vec<HpDrain>,
    pub manual_events: Vec<Event>,
    pub priority: Vec<Priority>,
    #[serde(skip)]
    pub(crate) samples: Vec<serde_json::Value>,
    #[serde(skip)]
    pub(crate) effects: Vec<(String, serde_json::Value)>,
}

enum Kind {
    Character { segment: usize, bound: Vec<Bound> },
    Special,
}
struct Contact {
    event: usize,
    kind: Kind,
}

pub(crate) struct Plan<'a> {
    team: &'a Team,
    compiled: Compiled,
    loadouts: Vec<Loadout>,
    equipment: crate::equipment::axis::Rules,
    contacts: Vec<Contact>,
    elements: [Element; 4],
    full_moon: bool,
    geo: resonance::Geo,
    healing: health::Bindings,
    refunds: Vec<bool>,
}

impl Team {
    fn initial_health(&self) -> Health {
        Health {
            ratios: self.initial_hp.unwrap_or([1.; 4]),
            ..Health::default()
        }
    }
    fn validate(&self) -> Result<()> {
        if let Some(ratios) = self.initial_hp {
            for (i, hp) in ratios.into_iter().enumerate() {
                if !(0. ..=1.).contains(&hp) {
                    return Err(Failure::new(
                        "input",
                        format!("team.initial_hp[{i}]"),
                        "expected a ratio from 0 to 1",
                    ));
                }
            }
        }
        for (role, profile) in self.profiles.iter().enumerate() {
            let path = format!("team.profiles[{role}]");
            let c = &profile.character;
            let r = &self.rotation.characters[role];
            if (
                c.name.as_str(),
                c.constellation,
                c.level,
                c.ascend,
                c.skill1,
                c.skill2,
                c.skill3,
            ) != (
                r.name.as_str(),
                r.constellation,
                r.level,
                r.ascend,
                r.skill1,
                r.skill2,
                r.skill3,
            ) {
                return Err(Failure::new(
                    "input",
                    format!("{path}.character"),
                    "character, constellation, level and talents must match rotation",
                ));
            }
            if !profile.buffs.is_empty() {
                return Err(Failure::new(
                    "input",
                    format!("{path}.buffs"),
                    "team buffs must come from resolved events",
                ));
            }
            if !catalog().contains_key(&c.name) {
                return Err(Failure::unsupported(
                    format!("{path}.character.name"),
                    &c.name,
                ));
            }
        }
        Ok(())
    }
}

fn branch(input: &Team, s: &Segment) -> Result<&'static str> {
    if let Some(model) = s.model.as_deref() {
        return match model {
            "direct.lunarCrystallize" => Ok("direct_mooncrystallize"),
            "direct.stellarConduct" | "reaction.stellarConduct" => Ok("direct_stellarconduct"),
            "direct.stellarSwirl" => Ok("direct_stellarswirl"),
            _ => Err(Failure::unsupported("damage_model", model)),
        };
    }
    let choice = input
        .rotation
        .selections
        .iter()
        .find(|a| a.action == s.action && a.part == s.part);
    Ok(
        if choice.is_some_and(|a| a.reactions.contains(&ManualReaction::Melt)) {
            "melt"
        } else if choice.is_some_and(|a| a.reactions.contains(&ManualReaction::Vaporize)) {
            "vaporize"
        } else {
            "normal"
        },
    )
}

impl<'a> Plan<'a> {
    pub(crate) fn prepare(team: &'a Team, refunds: &[bool]) -> Result<Self> {
        Self::prepare_inner(team, refunds, true)
    }

    fn prepare_inner(team: &'a Team, refunds: &[bool], scoring: bool) -> Result<Self> {
        team.validate()?;
        let compiled = team
            .rotation
            .compile_with_refunds(refunds)
            .map_err(|e| Failure::new("rotation", "team.rotation", e))?;
        if scoring && compiled.end == Time::default() {
            return Err(Failure::new(
                "team",
                "rotation.duration",
                "DPS requires a positive duration",
            ));
        }
        let roles = team
            .rotation
            .characters
            .each_ref()
            .map(|c| &catalog()[&c.name]);
        let elements = roles.map(|r| r.element);
        let hydro_resonance = elements.iter().filter(|&&e| e == Element::Hydro).count() >= 2;
        let full_moon = roles.iter().filter(|r| r.moonsign).count() >= 2;
        let mut profiles = team.profiles.clone();
        let mut loadouts = Vec::with_capacity(4);
        for (role, profile) in profiles.iter_mut().enumerate() {
            profile.character.skill2 = team.rotation.team_skill2(role, &elements);
            let name = &profile.character.name;
            profile.character.params = match name.as_str() {
                "Zibai" | "Linnea" | "Illuga" | "Columbina" => {
                    crate::rotation::lunar::neutral(name, &elements)
                }
                "Skirk" | "Mona" | "Vodyanitsa" | "Escoffier" | "Furina" => {
                    crate::rotation::freeze::neutral(name)
                }
                "Diona" | "Anastasya" | "Danica" | "AetherCryo" | "LumineCryo" => {
                    glimmer::neutral(name)
                }
                "Vesna" | "Sucrose" | "Faruzan" => wind::neutral(name),
                _ => crate::rotation::stellar::neutral(&profile.character),
            };
            if name == "Mitya" {
                profile.character.params["Mitya"]["core_mode"] = json!(0);
                profile.character.params["Mitya"]["beacons"] = json!(0);
            }
            loadouts.push(
                Loadout::prepare_team(profile, hydro_resonance)
                    .map_err(|e| e.at(format!("team.profiles[{role}]")))?,
            );
        }
        let healing = health::Bindings::prepare(&profiles, &compiled)?;
        let mut contacts = Vec::with_capacity(compiled.segments.len());
        for (event, e) in compiled.replay.events.iter().enumerate() {
            let kind = if e.is_character_hit() {
                let segment = compiled
                    .segments
                    .iter()
                    .position(|s| {
                        s.action == e.action
                            && s.part == e.part
                            && s.at == e.at
                            && s.targets == e.targets
                    })
                    .ok_or_else(|| {
                        Failure::new("team", &e.id, "missing resolved damage segment")
                    })?;
                let s = &compiled.segments[segment];
                let profile = &mut profiles[s.role];
                profile.character.params = s.params.clone();
                let name = &profile.character.name;
                if name == "Vesna" {
                    profile.character.params["Vesna"]
                        .as_object_mut()
                        .unwrap()
                        .remove("flat_inside_discipline");
                }
                if name == "Anastasya" {
                    let state = &mut profile.character.params["Anastasya"];
                    let values = state.as_object_mut().unwrap();
                    for k in ["c2_tap", "c2_hold", "c6_active"] {
                        values.remove(k);
                    }
                }
                if name == "Skirk" {
                    profile.character.skill1 = s.state["skill1"]
                        .as_u64()
                        .map_or(team.profiles[s.role].character.skill1, |n| n as usize);
                }
                if name == "Vodyanitsa" && s.index == 11 {
                    profile.character.params["Vodyanitsa"]["song_active"] =
                        json!(compiled.covered("vodySong", s.at));
                }
                let salon = name == "Furina" && s.state.get("hpDrain").is_some();
                let mut skill = Skill {
                    index: s.index,
                    config: if s.config == json!({}) {
                        json!("NoConfig")
                    } else {
                        s.config.clone()
                    },
                };
                if name == "Skirk" && s.state["skirkBurst"] == true {
                    // The single-hit slider starts at 50. The action clock
                    // stores the exact balance and clamped excess separately.
                    let extra = s.state["cunningBonus"].as_f64().unwrap_or(0.).floor() as usize;
                    skill.config["Skirk"]["cunning_stacks"] = json!(50 + extra);
                }
                if name == "Mitya" {
                    let steady = s.state["mityaSteady"] == true
                        || matches!(
                            s.state["mityaKind"].as_str(),
                            Some("overflow" | "detonation")
                        )
                        || s.state["stellarIndependent"] == 1.15;
                    if steady {
                        profile.character.params["Mitya"]["core_mode"] = json!(1);
                    }
                    if let Some(kind) = s.state["mityaKind"].as_str() {
                        skill.index = match kind {
                            "gradient" => 8,
                            "overflow" => 12,
                            "detonation" => 13,
                            "c4" => 15,
                            _ => unreachable!(),
                        };
                    }
                }
                let reaction = branch(team, s)?;
                let mut bound = Vec::with_capacity(if salon { 5 } else { 1 });
                for n in 0..if salon { 5 } else { 1 } {
                    if salon {
                        skill.config["Furina"]["hp_above50_count"] = json!(n);
                    }
                    let initial = if matches!(reaction, "vaporize" | "melt") {
                        "normal"
                    } else {
                        reaction
                    };
                    let mut hit = Bound::bind(profile, &skill, initial)
                        .map_err(|err| err.at(format!("team.contacts[{}]", e.id)))?;
                    if let Bound::Catalog(h) = &mut hit {
                        h.for_team(
                            profile,
                            s.element,
                            reaction,
                            s.state["ratio"].as_f64(),
                            s.state["hpRatioBonus"].as_f64().unwrap_or(0.),
                            s.talent_share,
                        )?;
                    }
                    if let Bound::Specific(h) = &mut hit {
                        let coefficient = e.special_before.map_or(1., |st| {
                            if reaction == "direct_stellarswirl" {
                                st.swirl_coefficient
                            } else {
                                st.coefficient
                            }
                        });
                        h.for_team(
                            profile,
                            s.element,
                            reaction,
                            s.state["stellarRatio"]
                                .as_f64()
                                .or_else(|| s.state["ratio"].as_f64()),
                            s.talent_share,
                            coefficient,
                        )?;
                    }
                    bound.push(hit);
                }
                Kind::Character { segment, bound }
            } else if matches!(&e.kind, EventKind::Special(SpecialKind::Hit(_))) {
                Kind::Special
            } else {
                continue;
            };
            contacts.push(Contact { event, kind });
        }
        let geo = resonance::Geo::new(&compiled, &elements);
        let equipment = crate::equipment::axis::Rules::new(team, &compiled, elements);
        Ok(Self {
            equipment,
            team,
            compiled,
            loadouts,
            contacts,
            elements,
            full_moon,
            geo,
            healing,
            refunds: refunds.to_vec(),
        })
    }
    fn role(&self, name: &str) -> Option<usize> {
        self.team
            .rotation
            .characters
            .iter()
            .position(|c| c.name == name)
    }
    fn panels_before_share(
        &self,
        base: &[Panel; 4],
        at: Position,
        hp: Health,
    ) -> Result<[Panel; 4]> {
        self.before_share_at(base, at, hp, at)
    }
    fn before_share_at(
        &self,
        base: &[Panel; 4],
        at: Position,
        hp: Health,
        gear_at: Position,
    ) -> Result<[Panel; 4]> {
        let mut panels = base.clone();
        self.equipment
            .base(self.team, &self.compiled, &mut panels, gear_at, hp)?;
        self.geo.panels(&self.compiled, &mut panels, at);
        self.freeze_panels(&mut panels, at, hp);
        self.stellar_panels(&mut panels, at);
        self.glimmer_panels(&mut panels, at, hp);
        self.wind_panels(&mut panels, at);
        self.lunar_panels(&mut panels, at)?;
        self.song_transfer(&mut panels, at)?;
        Ok(panels)
    }
    fn panels(&self, base: &[Panel; 4], at: Position, hp: Health) -> Result<[Panel; 4]> {
        self.panels_at(base, at, hp, at)
    }
    fn panels_at(
        &self,
        base: &[Panel; 4],
        at: Position,
        hp: Health,
        gear_at: Position,
    ) -> Result<[Panel; 4]> {
        let mut panels = self.before_share_at(base, at, hp, gear_at)?;
        if self.role("Sucrose").is_some() {
            self.sucrose_share(base, &mut panels, at, hp)?;
        }
        self.stellar_conversion(base, &mut panels)?;
        Ok(panels)
    }
    fn special(
        &self,
        base: &[Panel; 4],
        e: &Event,
        hit: &Impact,
        hp: &health::History,
        #[cfg(feature = "numeric")] output: Option<&mut crate::numeric::Path>,
    ) -> Result<Vec<crate::special::Contribution>> {
        let source = self.panels(base, hit.snapshot, hp.at(hit.snapshot))?;
        let mut by_target = Vec::with_capacity(e.targets.len());
        for (j, &target) in e.targets.iter().enumerate() {
            let mut panels = source.clone();
            for (role, p) in panels.iter_mut().enumerate() {
                let model = if hit.kind == ImpactKind::Harmony {
                    "reaction.lunarCrystallize"
                } else {
                    "reaction.stellarSwirl"
                };
                self.equipment.target(
                    &source,
                    p,
                    role,
                    e.at,
                    &e.before[j],
                    hit.element(),
                    Some(model),
                );
                if hit.kind == ImpactKind::Harmony {
                    self.lunar_hit(
                        p,
                        &source,
                        role,
                        hit.snapshot,
                        e.at,
                        None,
                        0,
                        hit.element(),
                        true,
                    );
                } else {
                    self.wind_reaction(p, &source, role, e, hit.kind, target);
                    if let Some(royal) = self.equipment.royal(role) {
                        p.add("Royal", CriticalAttacking, royal.shared_bonus(p));
                    }
                }
                p.finish()?;
            }
            by_target.push(panels);
        }
        let rows =
            |target: usize| &by_target[e.targets.iter().position(|&id| id == target).unwrap()];
        let scored = match self.team.damage_scope {
            DamageScope::All => e.targets.as_slice(),
            DamageScope::Single if e.targets.contains(&0) => &[0],
            DamageScope::Single => &[],
        };
        Ok(hit.contributions_with(
            scored,
            e.at,
            |role, target, _| Contributor {
                actor_id: &self.team.rotation.axis.members[role].slot,
                level: self.team.profiles[role].character.level,
                defense: rows(target)[role][DEF],
                modifiers: if hit.kind == ImpactKind::Harmony {
                    lunar::modifiers(&rows(target)[role])
                } else {
                    wind::modifiers(&rows(target)[role], hit.element())
                },
            },
            |role, target, element, at| {
                self.team.profiles[role].resistance(element)
                    - rows(target)[role][ResMinusBase]
                    - rows(target)[role][crate::panel::elements(element).1]
                    - if element == Element::Geo {
                        self.geo.shred(target, at)
                    } else {
                        0.
                    }
            },
            #[cfg(feature = "numeric")]
            output,
        ))
    }
    fn base(&self, artifacts: &[Vec<Piece>; 4]) -> Result<[Panel; 4]> {
        let mut base = std::array::from_fn(|_| Panel::new(false));
        for (i, gear) in artifacts.iter().enumerate() {
            let refs: Vec<_> = gear.iter().collect();
            base[i] = self.loadouts[i]
                .equip(&refs, None)
                .map_err(|e| e.at(format!("team.profiles[{i}]")))?;
        }
        Ok(base)
    }
    pub(crate) fn constraint_panels(&self, artifacts: &[Vec<Piece>; 4]) -> Result<[Panel; 4]> {
        self.panels(
            &self.base(artifacts)?,
            Position {
                time: Time::default(),
                root: i32::MIN,
                order: i32::MIN,
                step: 0,
            },
            self.team.initial_health(),
        )
    }
    pub(crate) fn score(&self, artifacts: &[Vec<Piece>; 4], detail: bool) -> Result<Report> {
        self.score_with_decisions(artifacts, detail, &self.refunds)
    }
    pub(crate) fn score_with_decisions(
        &self,
        artifacts: &[Vec<Piece>; 4],
        detail: bool,
        bits: &[bool],
    ) -> Result<Report> {
        self.score_impl(
            artifacts,
            detail,
            bits,
            false,
            #[cfg(feature = "numeric")]
            None,
        )
    }
    pub(crate) fn score_for_view(
        &self,
        artifacts: &[Vec<Piece>; 4],
        bits: &[bool],
    ) -> Result<Report> {
        self.score_impl(
            artifacts,
            true,
            bits,
            true,
            #[cfg(feature = "numeric")]
            None,
        )
    }
    #[cfg(feature = "numeric")]
    pub(crate) fn numbers(
        &self,
        artifacts: &[Vec<Piece>; 4],
        bits: &[bool],
    ) -> Result<(crate::numeric::Path, Vec<Roll>)> {
        let mut out = crate::numeric::Path::default();
        let result = self.score_impl(artifacts, false, bits, false, Some(&mut out))?;
        out.duration = result.duration;
        Ok((out, result.rolls))
    }
    fn score_impl(
        &self,
        artifacts: &[Vec<Piece>; 4],
        detail: bool,
        bits: &[bool],
        view: bool,
        #[cfg(feature = "numeric")] mut output: Option<&mut crate::numeric::Path>,
    ) -> Result<Report> {
        let base = self.base(artifacts)?;
        let history = self.health(&base, detail, bits)?;
        let mut song = history.recordings.song();
        let mut royal: [_; 4] = std::array::from_fn(|i| self.equipment.royal(i));
        let mut hits = Vec::new();
        let mut contributions = [0.; 4];
        let mut critical = [0.; 4];
        let mut non_critical = [0.; 4];
        for contact in &self.contacts {
            let e = &self.compiled.replay.events[contact.event];
            let health = history.at(e.at);
            let mut add =
                |role: usize, target, index, snapshot, element, damage: Damage, analysis| {
                    contributions[role] += damage.expectation;
                    critical[role] += damage.critical;
                    non_critical[role] += damage.non_critical;
                    if detail {
                        let (category, model) = match &contact.kind {
                            Kind::Character { segment, .. } => {
                                let s = &self.compiled.segments[*segment];
                                (s.category.clone(), s.model.clone())
                            }
                            Kind::Special => {
                                let model = if element == Element::Geo {
                                    "reaction.lunarCrystallize"
                                } else {
                                    "reaction.stellarSwirl"
                                };
                                ("reaction".into(), Some(model.into()))
                            }
                        };
                        hits.push(Hit {
                            event_id: e.id.clone(),
                            active: e.active,
                            action: e.action.clone(),
                            part: e.part.clone(),
                            category,
                            model,
                            at: e.at,
                            snapshot,
                            role,
                            index,
                            target,
                            element,
                            damage,
                            health,
                            analysis,
                        });
                    }
                };
            match &contact.kind {
                Kind::Character { segment, bound } => {
                    let s = &self.compiled.segments[*segment];
                    let (uses, flat) =
                        song.use_hit(s.at, s.role == e.active, &s.category, e.targets.len());
                    let at = s.snapshot.unwrap_or(s.at);
                    let gear_at = s
                        .snapshot
                        .unwrap_or_else(|| self.equipment.time(s.at, contact.event));
                    let source = self.panels_at(&base, at, history.at(at), gear_at)?;
                    let bound = if bound.len() == 1 {
                        &bound[0]
                    } else {
                        &bound[history.eligible(&s.action, &s.part)?]
                    };
                    // All targets evaluate the same pre-contact state. A
                    // shared attack advances the distribution once.
                    let before = royal[s.role];
                    for (j, status) in e.before.iter().enumerate() {
                        let scored =
                            self.team.damage_scope != DamageScope::Single || status.target == 0;
                        if !scored && (j != 0 || before.is_none()) {
                            continue;
                        }
                        let mut p = source[s.role].clone();
                        self.freeze_hit(&mut p, &source, s, e, j, health);
                        self.stellar_hit(&mut p, &source, s, e, j);
                        self.glimmer_hit(&mut p, &source, s);
                        self.wind_hit(&mut p, &source, s, e, j);
                        self.lunar_hit(
                            &mut p,
                            &source,
                            s.role,
                            at,
                            s.at,
                            Some(s),
                            j,
                            s.element,
                            s.model.as_deref() == Some("direct.lunarCrystallize"),
                        );
                        p.add("resonance", CriticalRate, status.resonance_crit);
                        self.equipment.target(
                            &source,
                            &mut p,
                            s.role,
                            s.at,
                            status,
                            s.element,
                            s.model.as_deref(),
                        );
                        self.equipment.echoes(contact.event, &mut p);
                        if let Some(mut counter) = before {
                            let gain = if let Some(&bonus) = history.royal.get(&(contact.event, j))
                            {
                                bonus
                            } else {
                                let bonus = counter.contact(&p, s);
                                if j == 0 {
                                    royal[s.role] = Some(counter);
                                }
                                bonus
                            };
                            p.add("Royal", CriticalAttacking, gain);
                        }
                        if !scored {
                            continue;
                        }
                        if j < uses {
                            p.add("SongOfDaysPast", ExtraDmgBase, flat);
                        }
                        p.add("omen", BonusBase, status.omen_bonus);
                        p.add("superconduct", ResMinusPhysical, status.physical_res_minus);
                        p.add("overload", ResMinusElectro, status.pyro_electro_res_minus);
                        p.add("overload", ResMinusPyro, status.pyro_electro_res_minus);
                        p.add(
                            "Geo resonance",
                            ResMinusGeo,
                            self.geo.shred(status.target, s.at),
                        );
                        p.finish()?;
                        #[cfg(feature = "numeric")]
                        if let Some(path) = output.as_deref_mut() {
                            let terms = bound.factors(&p).map_err(|err| err.at(&e.id))?;
                            path.hit(e.at, s.role, status.target, terms);
                            continue;
                        }
                        let (damage, analysis) = if view {
                            bound
                                .describe_with_damage(
                                    &p,
                                    branch(self.team, s)?,
                                    &self.team.rotation.characters[s.role].name,
                                )
                                .map_err(|err| err.at(&e.id))?
                        } else {
                            (
                                bound.calculate(&p).map_err(|err| err.at(&e.id))?,
                                serde_json::Value::Null,
                            )
                        };
                        add(
                            s.role,
                            status.target,
                            Some(s.index),
                            s.snapshot,
                            s.element,
                            damage,
                            analysis,
                        );
                    }
                }
                Kind::Special => {
                    let EventKind::Special(SpecialKind::Hit(hit)) = &e.kind else {
                        unreachable!()
                    };
                    let source = if view {
                        Some(self.panels(&base, hit.snapshot, history.at(hit.snapshot))?)
                    } else {
                        None
                    };
                    for contribution in self.special(
                        &base,
                        e,
                        hit,
                        &history,
                        #[cfg(feature = "numeric")]
                        output.as_deref_mut(),
                    )? {
                        add(
                            contribution.role,
                            contribution.target,
                            None,
                            Some(hit.snapshot),
                            hit.element(),
                            contribution.damage,
                            source.as_ref().map_or(serde_json::Value::Null,|panels| {
                                let role=contribution.role;
                                let skill=match hit.kind {
                                    ImpactKind::Harmony=>"月笼谐奏",
                                    ImpactKind::Wind=>"星扩散·风伤",
                                    ImpactKind::Vortex=>"星涡爆发",
                                };
                                json!({"skill":skill,"kind":"reaction","element":hit.element(),"normal":contribution.damage,
                                    "detail":hit,"panel":panels[role].describe(&self.team.rotation.characters[role].name)})
                            }),
                        );
                    }
                }
            }
        }
        let bubbles = history
            .recordings
            .bubbles
            .iter()
            .copied()
            .map(crate::equipment::axis::Pulse::bubble);
        for pulse in self.equipment.pulses.iter().copied().chain(bubbles) {
            let role = pulse.role;
            let at = pulse.at;
            let time = at.time;
            if time > self.compiled.end
                || time == self.compiled.end
                    && self.team.rotation.axis.end_hit == crate::timeline::EndHit::Exclude
            {
                continue;
            }
            let health = history.at(at);
            let sampled = pulse.snapshot.unwrap_or(at);
            let source = self.panels(&base, sampled, history.at(sampled))?;
            let profile = &self.team.profiles[role];
            for target in 0..self.compiled.replay.targets.len() {
                if pulse.target.is_some_and(|j| j != target)
                    || self.team.damage_scope == DamageScope::Single && target != 0
                {
                    continue;
                }
                let (factors, p) =
                    self.equipment
                        .factors(self.team, &self.compiled, &pulse, target, &source);
                #[cfg(feature = "numeric")]
                if let Some(path) = output.as_deref_mut() {
                    path.hit(at, role, target, crate::numeric::Factors::Ordinary(factors));
                    continue;
                }
                let damage = factors.damage(false, pulse.name)?;
                contributions[role] += damage.expectation;
                critical[role] += damage.critical;
                non_critical[role] += damage.non_critical;
                if detail {
                    // The score already includes the probability. The event
                    // view displays damage given a proc and weights its state.
                    let (damage, analysis) = if view {
                        let mut conditional = factors;
                        conditional.final_multiplier = 1.;
                        let amount = conditional.damage(false, pulse.name)?;
                        let data = json!({
                            "skill":pulse.label,"kind":"equipment","element":"Physical",
                            "normal":amount,"detail":conditional,"event_probability":pulse.probability,
                            "panel":p.describe(&profile.character.name)
                        });
                        (amount, data)
                    } else {
                        (damage, serde_json::Value::Null)
                    };
                    hits.push(Hit {
                        event_id: format!(
                            "equipment/{}/{role}/{}/{}",
                            pulse.name,
                            pulse.origin,
                            time.ticks()
                        ),
                        active: self.compiled.active_at(at),
                        action: pulse.name.into(),
                        part: pulse.origin.to_string(),
                        category: "equipment".into(),
                        model: None,
                        at,
                        snapshot: pulse.snapshot,
                        index: None,
                        role,
                        target,
                        element: Element::Physical,
                        damage,
                        health,
                        analysis,
                    });
                }
            }
        }
        if detail && (!history.recordings.bubbles.is_empty() || !self.equipment.pulses.is_empty()) {
            hits.sort_by_key(|h| h.at);
        }
        let damage = finite("team", "damage", contributions.iter().sum())?;
        let duration = self.compiled.end.seconds();
        let dps = finite("team", "dps", damage / duration)?;
        let samples = if view {
            self.health_samples(&base, &history)?
        } else {
            Vec::new()
        };
        Ok(Report {
            samples,
            effects: if view {
                self.effect_samples(&mut hits)
            } else {
                Vec::new()
            },
            damage,
            dps,
            duration,
            contributions,
            critical,
            non_critical,
            hits,
            rolls: history.rolls,
            heals: history.heals,
            resources: if detail {
                self.compiled.resources.clone()
            } else {
                Vec::new()
            },
            energy: if detail {
                self.compiled.energy.clone()
            } else {
                Vec::new()
            },
            hp_drains: if detail {
                self.compiled.hp_drains.clone()
            } else {
                Vec::new()
            },
            manual_events: if detail {
                self.compiled
                    .replay
                    .events
                    .iter()
                    .filter(|event| matches!(event.kind, EventKind::Manual { .. }))
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            },
            priority: if detail {
                self.compiled.replay.priority.clone()
            } else {
                Vec::new()
            },
        })
    }
}

pub fn evaluate(team: &Team, refunds: &[bool]) -> Result<Report> {
    let plan = Plan::prepare(team, refunds)?;
    let mut artifacts = std::array::from_fn(|_| Vec::new());
    for (i, profile) in team.profiles.iter().enumerate() {
        artifacts[i] =
            pieces(&profile.artifacts).map_err(|e| e.at(format!("team.profiles[{i}]")))?;
    }
    plan.score(&artifacts, true)
}

pub(crate) fn preview(team: &Team) -> Result<serde_json::Value> {
    preview::evaluate(team)
}
