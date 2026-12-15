//! A timed weapon computes only the condition fields. Static stats and all
//! refinement tables remain shared with the single-character calculator.
mod clocks;
mod party;
use super::{facts::*, Rules};
use crate::{
    equipment::{
        fields,
        weapons::{Conversions, Passive},
    },
    input::Weapon,
    panel::{Panel, Stat::*},
    rotation::Compiled,
    team::{Health, Team},
    timeline::{Element, HitStatus, ManualReaction, Position, Time},
    Failure, Result,
};

/// Remaining configurable bows use the manually supplied single-character
/// fields in the published action kernel as well.
pub(in crate::equipment) fn timed(name: &str, kind: &str) -> bool {
    if kind == "Bow" {
        return matches!(
            name,
            "AlleyHunter"
                | "AmosBow"
                | "AquaSimulacra"
                | "Cloudforged"
                | "DaybreakChronicles"
                | "FadingTwilight"
                | "FlowerWreathedFeathers"
                | "GoldenFrostboundOath"
                | "Hamayumi"
                | "MouunsMoon"
                | "PrototypeCrescent"
                | "SharpshootersOath"
                | "Silverdawn"
                | "Slingshot"
                | "ThunderingPulse"
        );
    }
    fields::weapon_fields(name).is_some_and(|f| !f.is_empty())
}

pub(super) struct Spec {
    pub weapon: Weapon,
    pub owner: String,
    pub kind: String,
    pub timed: bool,
    support_base_offset: f64,
}
impl Spec {
    pub fn new(team: &Team, i: usize) -> Self {
        let p = &team.profiles[i];
        let c = &p.character;
        let kind = crate::catalog::character(&c.name, c.level, c.ascend)
            .unwrap()
            .weapon;
        // The published team support formula reads the bow before the
        // Silverdawn adjustment. Its own attack still uses the full value.
        let support_base_offset = if p.weapon.name == "Silverdawn" {
            crate::catalog::weapon("Silverdawn", p.weapon.level, p.weapon.ascend)
                .unwrap()
                .atk
                - crate::catalog::weapon("HuntersBow", 1, false).unwrap().atk
        } else {
            0.
        };
        Self {
            weapon: p.weapon.clone(),
            owner: c.name.clone(),
            timed: timed(&p.weapon.name, &kind),
            kind,
            support_base_offset,
        }
    }
    fn name(&self) -> &str {
        &self.weapon.name
    }
    fn rank(&self) -> f64 {
        self.weapon.refine as f64
    }
}

fn flag(b: bool) -> f64 {
    u8::from(b) as f64
}

fn manual(team: &Team, i: usize, key: &str) -> Result<f64> {
    let name = &team.profiles[i].weapon.name;
    let value = &team.weapon_conditions[i][name][key];
    if value.is_null() {
        return Ok(0.);
    }
    value.as_f64().ok_or_else(|| {
        Failure::unsupported(format!("team.weapon_conditions[{i}].{name}.{key}"), value)
    })
}

impl Rules {
    pub(crate) fn support_base_attack(&self, role: usize, p: &Panel) -> f64 {
        p[ATKBase] - self.weapons[role].support_base_offset
    }

    pub(super) fn aura(&self, role: usize, p: &mut Panel, status: &HitStatus) {
        let w = &self.weapons[role];
        let wet = status.aura.hydro.amount > 0.;
        let electro = status.aura.electro.amount > 0.;
        let step = w.rank() - 1.;
        let value = match w.name() {
            "CoolSteel" if wet || status.aura.cryo_affected() => 0.12 * (1. + 0.25 * step),
            "BloodstainedGreatsword" if electro => 0.12 * (1. + 0.25 * step),
            "MagicGuide" if wet || electro => 0.12 * (1. + 0.25 * step),
            "DragonsBane" if wet => 0.2 + 0.04 * step,
            "Rainslasher" if wet || electro => 0.2 + 0.04 * step,
            "LionsRoar" if electro => 0.2 + 0.04 * step,
            _ => return,
        };
        p.add(w.name(), BonusBase, value);
    }

    pub(super) fn weapon_panels(
        &self,
        team: &Team,
        compiled: &Compiled,
        p: &mut [Panel; 4],
        at: Position,
        hp: Health,
    ) -> Result<()> {
        let mut conversions: [Conversions; 4] = Default::default();
        let initial_er = p.each_ref().map(|panel| panel[Recharge]);
        for (i, spec) in self.weapons.iter().enumerate() {
            if spec.timed {
                conversions[i] = self.fields(team, compiled, i, at, &hp, &mut p[i])?;
            }
        }
        self.party(team, compiled, p, at, &hp)?;
        for (i, panel) in p.iter_mut().enumerate() {
            let name = self.weapons[i].name();
            let recharge = panel[Recharge];
            panel.finish()?;
            conversions[i].apply(name, panel)?;
            // The Emblem in the base build used pre-weapon ER. Add only
            // the change caused by the current cast. Xiphos comes later.
            if panel.has_four_piece("EmblemOfSeveredFate") {
                let prior = recharge - initial_er[i];
                let gain = (0.25 * recharge).min(0.75) - (0.25 * (recharge - prior)).min(0.75);
                panel.add("EmblemOfSeveredFate", BonusElementalBurst, gain);
            }
        }
        self.derived(compiled, p, at, &hp)?;
        Ok(())
    }

    fn fields(
        &self,
        team: &Team,
        compiled: &Compiled,
        i: usize,
        at: Position,
        hp: &Health,
        p: &mut Panel,
    ) -> Result<Conversions> {
        let spec = &self.weapons[i];
        let n = spec.name();
        let role = &self.facts.roles[i];
        let live = &hp.equipment[i];
        let on = compiled.active_at(at) == i;
        let full = role.max_energy != 0. && role.energy(at) == role.max_energy;
        let recent = |kind, ms| role.hit(kind, at, ms);
        let front = |kind: Kind, ms| {
            role.hits
                .iter()
                .any(|h| h.on && h.kind == kind && within(h.at, at, ms))
        };
        let skill = |ms| role.cast(Kind::Skill, at, ms).is_some();
        let burst = |ms| role.cast(Kind::Burst, at, ms).is_some();
        let cast_stacks = |span, cap| stacks(role.casts(Kind::Skill), at, span, cap, 0) as f64;
        let cast_gap =
            |gap, span| spaced(role.casts(Kind::Skill), gap).any(|t| within(t, at, span));
        let react = |span| self.facts.own(i).any(|h| within(h.at, at, span));
        let shield = || self.facts.shield(compiled, at);
        let counts = |el| self.elements.iter().filter(|&&v| v == el).count() as f64;
        let layers = |kind: Kind, span, cap, gap| {
            stacks(
                role.hits
                    .iter()
                    .filter(|h| h.on && h.kind == kind)
                    .map(|h| h.at),
                at,
                span,
                cap,
                gap,
            ) as f64
        };
        let stack_all = |span, cap, gap| {
            stacks(
                role.hits.iter().filter(|h| h.on).map(|h| h.at),
                at,
                span,
                cap,
                gap,
            ) as f64
        };
        let hits = |kind: Kind, span, cap, gap, on_field: bool| {
            spaced(
                role.hits
                    .iter()
                    .filter(|h| h.kind == kind && (!on_field || h.on))
                    .map(|h| h.at),
                gap,
            )
            .filter(|&t| within(t, at, span))
            .count()
            .min(cap) as f64
        };
        let resolve = |p: &mut Panel, fields: &[(&'static str, f64)]| {
            Passive::resolve(
                &spec.weapon,
                &spec.kind,
                &spec.owner,
                self.elements[i],
                p,
                fields,
            )
        };
        macro_rules! fields {
            ($($key:ident:$value:expr),* $(,)?) => { resolve(p,&[$((stringify!($key),$value)),*]) }
        }
        use Kind::*;
        match n {
            "MistsplitterReforged" => {
                fields!(emblem_level:flag(!full)+flag(burst(10000))+flag(recent(Normal,5000)))
            }
            "Azurelight" => {
                fields!(after_skill:flag(skill(12000)),zero_energy:flag(role.energy(at)==0.))
            }
            "WolfFang" => {
                fields!(e_stack:layers(Skill,10000,4,100),q_stack:layers(Burst,10000,4,100))
            }
            "KeyOfKhajNisut" => fields!(stack:layers(Skill,20000,3,300),rate:0.),
            "PeakPatrolSong" => {
                fields!(stack:stacks(self.facts.peaks(i),at,6000,2,0) as f64,rate:0.)
            }
            "HaranGeppakuFutsu" => fields!(stack:self.facts.haran(i,at)),
            "TheAlleyFlash" => fields!(rate:1.),
            "SkyriderSword" => fields!(rate:flag(burst(15000))),
            "DarkIronSword" => {
                fields!(rate:flag(self.facts.own(i).any(|h|h.active==i && h.kind.elements().contains(&Element::Electro) && within(h.at,at,12000))))
            }
            "HarbingerOfDawn" => fields!(rate:flag(hp.ratios[i] > 0.9)),
            "PrototypeRancour" | "Whiteblind" | "SkyriderGreatsword" => {
                let sword = n == "PrototypeRancour";
                fields!(stack:stacks(role.hits.iter().filter(|h|(sword || h.on) && matches!(h.kind,Normal|Charged)).map(|h|h.at),at,6000,4,if sword {300} else {500}) as f64)
            }
            "IronSting" => fields!(stack:stack_all(6000,2,1000)),
            "FleuveCendreFerryman" => fields!(rate:flag(skill(5000))),
            "AthameArtis" => fields!(rate:flag(recent(Burst,3000)),magus:0.),
            "FinaleOfTheDeep" | "FlowingPurity" => {
                fields!(rate1:flag(cast_gap(10000,15000)),rate2:0.)
            }
            "FluteOfEzpitzal" | "FootprintOfTheRainbow" => fields!(rate:flag(skill(15000))),
            "LightOfFoliarIncision" => fields!(rate:self.facts.foliar(i,at)),
            "CinnabarSpindle" => {
                fields!(rate:flag(spaced(role.hits(Skill),1500).any(|p| p<=at && at.time < p.time + Time::ms(100))))
            }
            "CursedBlade" => {
                fields!(rate:flag(spaced(role.hits.iter().filter(|h|h.on && matches!(h.kind,Normal|Charged|Plunge)).map(|h|h.at),8000).any(|p|within(p,at,8000))))
            }
            "CalamityOfEshu" | "TheBell" => fields!(rate:flag(shield())),
            "SerenitysCall" => fields!(rate:flag(react(12000)),full_moon:flag(self.moon==2)),
            "LightbearingMoonshard" => fields!(extra_active:flag(skill(5000)),rate:1.),
            "HereticsMoltenBlade" => fields!(movement_rate:manual(team,i,"movement_rate")?,rate:1.),
            "ExaiphanesBlade" => fields!(active:0.,resonated_elements:0.,rate:0.),
            "Absolution" => fields!(stack:0.),
            "SplendorOfTranquilWaters" => {
                fields!(stack1:live.own.value(at),stack2:live.others.value(at))
            }
            "MoonweaverDawn" => fields!(max_energy:role.max_energy),
            "SummitShaper" | "VortexVanquisher" | "MemoryOfDust" | "TheUnforged" => {
                fields!(stack:stack_all(8000,5,300),shield_rate:flag(shield()))
            }
            "TheDockhandsAssistant" | "PortablePowerSaw" | "ProspectorsDrill" => {
                fields!(stack:live.marks.value(at))
            }
            "BlackcliffLongsword"
            | "BlackcliffSlasher"
            | "BlackcliffAgate"
            | "BlackcliffPole"
            | "AmosBow" => fields!(stack:manual(team,i,"stack")?),
            "TwinNephrite" | "UltimateOverlordsMegaMagicSword" => {
                fields!(rate:manual(team,i,"rate")?)
            }
            "TalkingStick" => fields!(rate1:manual(team,i,"rate1")?,rate2:manual(team,i,"rate2")?),
            "LithicSpear" | "LithicBlade" => {
                fields!(liyue_count:self.weapons.iter().filter(|v| v.owner=="Qiqi").count() as f64)
            }
            "BeaconOfTheReedSea" => {
                fields!(rate_atk:0.5*flag(recent(Skill,8000)),rate_hp:flag(!shield()))
            }
            "MasterKey" => fields!(enable:flag(react(12000)),moon_state:self.moon as f64),
            "FlameForgedInsight" => {
                fields!(uptime:flag(spaced(self.facts.own(i).filter(|h|h.kind==Reaction::Manual(ManualReaction::ElectroCharged)).map(|h|h.at),15000).any(|t|within(t,at,15000))))
            }
            "ATeaspoonOfTranscendence" => {
                fields!(atk_active:1.,transcend_stacks:hits(Charged,5000,3,200,true))
            }
            "FerrousShadow" => fields!(rate:flag(hp.ratios[i] < 0.65+0.05*spec.rank())),
            "FruitfulHook" => fields!(rate:flag(front(Plunge,10000))),
            "MailedFlower" => {
                fields!(rate:flag(front(Skill,8000)||self.facts.own(i).any(|h|h.active==i && within(h.at,at,8000))))
            }
            "FangOfTheMountainKing" => fields!(stack:hits(Skill,6000,6,500,true)),
            "Quartz" => {
                fields!(rate:flag(self.facts.own(i).any(|h|h.active==i && h.kind.elements().contains(&Element::Pyro) && within(h.at,at,12000))))
            }
            "EarthShaker" => {
                fields!(rate:flag(self.facts.reactions.iter().any(|h|h.kind.elements().contains(&Element::Pyro) && within(h.at,at,8000))))
            }
            "TidalShadow" => fields!(rate:flag(at.time < live.healed_until)),
            "Verdict" => fields!(stack:self.facts.verdict(i,at)),
            "GestOfTheMightyWolf" => fields!(stack:self.facts.wolf(i,at),ritual_active:0.),
            "AThousandBlazingSuns" => fields!(rate1:self.facts.suns(i,at),rate2:0.),
            "SerpentSpine" => fields!(stack:self.facts.spine(i,at)),
            "StaffOfHoma" => fields!(be50_rate:flag(hp.ratios[i]<0.5)),
            "StaffOfTheScarletSands" => fields!(stack:hits(Skill,10000,3,0,true)),
            "CalamityQueller" => {
                fields!(stack:role.cast(Skill,at,20000).map_or(0.,|s|(at.time-s.time).seconds().floor().min(6.)),backend_rate:flag(!on))
            }
            "PrimordialJadeWingedSpear" => {
                let stack = stack_all(6000, 7, 300);
                fields!(stack:stack,full_rate:flag(stack==7.))
            }
            "EngulfingLightning" => fields!(rate:flag(burst(12000))),
            "PrototypeStarglitter" => fields!(stack:cast_stacks(12000,2)),
            "MountainBracingBolt" => {
                fields!(rate:flag(self.facts.roles.iter().enumerate().any(|(r,s)|r!=i && s.casts(Skill).any(|t|within(t,at,8000)))))
            }
            "SacrificersStaff" => fields!(stack:hits(Skill,6000,3,0,false)),
            "BalladOfTheFjords" => {
                fields!(use_effect:flag((0..4).filter(|&j| !self.elements[..j].contains(&self.elements[j])).count()>=3))
            }
            "MissiveWindspear" => fields!(rate:flag(react(10000))),
            "Deathmatch" => fields!(ge2:0.),
            "BlackTassel" => fields!(rate:flag(team.enemy_is_slime)),
            "SymphonistOfScents" => fields!(off_field_rate:flag(!on),sweet_echoes_rate:0.),
            "LumidouceElegy" => fields!(stack:0.),
            "BloodsoakedRuins" => fields!(after_burst_rate:flag(burst(3500)),elegy_active:0.),
            "CrimsonMoonsSemblance" => {
                fields!(rate1:flag(live.bond>0.),rate2:flag(live.bond_ratio>=0.30))
            }
            "ProspectorsShovel" | "BlackmarrowLantern" => fields!(moon_state:self.moon as f64),
            "WhitelakeFrostfeather" => fields!(stack:hits(Skill,8000,3,0,false),rate:1.),
            "FracturedHalo" => {
                fields!(after_skill_burst:flag(skill(20000)||burst(20000)),has_shield:0.)
            }
            "Frostbreath" => {
                fields!(active:flag(spaced(self.facts.own(i).filter(|h| h.kind.elements().iter().any(|e|matches!(e,Element::Cryo|Element::Hydro))).map(|h|h.at),16000).any(|p|within(p,at,15000))),rate:1.,energy_rate:0.)
            }
            "OathswornEye" | "RingOfYaxche" | "TamayurateiNoOhanashi" => {
                fields!(rate:flag(skill(10000)))
            }
            "WaveridingWhirl" => {
                fields!(rate:flag(cast_gap(15000,10000)),hydro_count:counts(Element::Hydro))
            }
            "SacrificialJade" => fields!(rate:self.facts.jade(i,at)),
            "SolarPearl" => {
                fields!(rate1:flag(front(Normal,6000)),rate2:flag(front(Skill,6000)||front(Burst,6000)))
            }
            "DodocoTales" => {
                fields!(rate1:flag(front(Normal,6000)),rate2:flag(front(Charged,6000)))
            }
            "JadeFallsSplendor" => fields!(rate:flag(burst(3000))),
            "LostPrayerToTheSacredWinds" => {
                fields!(stack:if on {((at.time-self.facts.entered(at)).seconds()/4.).floor().min(4.)} else {0.})
            }
            "AmberBead" => fields!(stack:hits(Normal,6000,2,0,true)),
            "MappaMare" => {
                fields!(stack:stacks(self.facts.own(i).filter(|h| h.active==i).map(|h|h.at),at,10000,2,0) as f64)
            }
            "FruitOfFulfillment" => fields!(stack:self.facts.fruit(i,at)),
            "AThousandFloatingDreams" => {
                let count = counts(self.elements[i]) - 1.;
                fields!(same_count:count,diff_count:3.-count)
            }
            "TomeOfTheEternalFlow" | "CashflowSupervision" => fields!(stack:live.front.value(at)),
            "SunnyMorningSleepIn" => {
                fields!(rate1:0.,rate2:flag(recent(Skill,9000)),rate3:flag(recent(Burst,30000)))
            }
            "EmeraldOrb" => {
                fields!(rate:flag(self.facts.own(i).any(|h| matches!(h.kind,Reaction::Frozen|Reaction::Manual(ManualReaction::Vaporize|ManualReaction::ElectroCharged)) && within(h.at,at,12000))))
            }
            "BalladOfTheBoundlessBlue" => {
                fields!(stack:spaced(role.hits.iter().filter(|h|h.on && matches!(h.kind,Normal|Charged)).map(|h|h.at),300).filter(|&t|within(t,at,6000)).count().min(3) as f64)
            }
            "KagurasVerity" => {
                let stack = cast_stacks(24000, 3);
                p.add(
                    n,
                    EnhanceStellarSuperconduct,
                    (0.09 + 0.03 * spec.rank()) * stack,
                );
                fields!(stack:stack,full_rate:flag(stack==3.))
            }
            "StarcallersWatch" => fields!(use_buff:0.,rate:0.),
            "TulaytullahsRemembrance" => fields!(stack:self.facts.tulay(i,at,on)),
            "SurfsUp" => fields!(stack:self.facts.surfs(i,at)),
            "VividNotions" => {
                fields!(rate1:self.facts.notions(i,at,true),rate2:self.facts.notions(i,at,false))
            }
            "ReliquaryOfTruth" => {
                fields!(false_secret_active:flag(skill(12000)),true_moon_active:0.,skill_rate:flag(skill(12000)),lunar_rate:0.,overlap_rate:0.)
            }
            "DawningFrost" => {
                fields!(rate_charged:flag(front(Charged,10000)),rate_skill:flag(front(Skill,10000)))
            }
            "EtherlightSpindlelute" => fields!(rate:flag(skill(20000))),
            "NocturnesCurtainCall" => {
                fields!(sacred_wine_uptime:flag(role.lunar.iter().any(|&p|within(p,at,12000))||self.facts.own(i).any(|h| h.kind==Reaction::Lunar && within(h.at,at,12000))))
            }
            "AngelosHeptades" => fields!(shield_rate:0.),
            "ClashOfKings" => {
                let active = flag(spaced(role.casts(Skill), 12000).any(|p| {
                    within(p, at, 6000)
                        || within(p, at, 12000)
                            && role.hits.iter().any(|h| {
                                h.on && h.kind == Charged && h.at < at && within(p, h.at, 6000)
                            })
                }));
                fields!(active:active,rate:active)
            }
            "NightweaversLookingGlass" => {
                fields!(northernmost_runo_active:flag(matches!(self.elements[i],Element::Hydro|Element::Dendro) && recent(Skill,4500)),crescent_verse_active:0.,skill_rate:1.,lunar_rate:0.,overlap_rate:0.)
            }
            "TheWidsith" => {
                let active = live.theme_until > at.time;
                fields!(t1_rate:flag(active && live.theme==1),t2_rate:flag(active && live.theme==2),t3_rate:flag(active && live.theme==3))
            }
            "ThunderingPulse" => {
                fields!(stack:flag(!full)+flag(skill(10000))+flag(recent(Normal,5000)))
            }
            "Hamayumi" => fields!(rate:flag(full)),
            "Cloudforged" => {
                fields!(stack:role.casts(Burst).filter(|&t| within(t,at,18000) && role.energy(t)>0.).count().min(2) as f64)
            }
            "AquaSimulacra" => fields!(is_enemy_around:1.),
            "AlleyHunter" => fields!(stack:self.facts.alley(i,at)),
            "Slingshot" => fields!(is_effect:1.,rate:0.),
            "GoldenFrostboundOath" => fields!(rate:flag(self.facts.favor(i,at)),rate2:0.),
            "HymnOfTheMaelstrom" => {
                fields!(hp:0.,stacks:live.hymn(at),boosted:flag(self.facts.boosted(at)),on_field:0.)
            }
            "FadingTwilight" => fields!(state:self.facts.twilight(i,at)),
            "BeyondTheChrysalis" => {
                let mut loyal = false;
                let mut rebel = false;
                for (index, (t, _)) in role
                    .commands
                    .iter()
                    .filter(|(t, k)| t.time >= self.facts.entered(at) && matches!(k, Skill | Burst))
                    .enumerate()
                {
                    if on && within(*t, at, 10000) {
                        loyal |= index % 3 == 0;
                        rebel |= index % 3 == 1;
                    }
                }
                fields!(loyal_rate:100.*flag(loyal),rebel_rate:100.*flag(rebel),plenty_rate:0.,on_field:flag(on))
            }
            "DaybreakChronicles" => fields!(rate:0.,magus:0.),
            "DisasterAndRemorse" => {
                let (wushe, wuyu) = self.facts.disaster(i, at);
                fields!(rate_wushe:wushe,rate_wuyu:wuyu,is_secret_arts:0.)
            }
            "ForgedByTheGoldenMelody" => {
                let phase = |t: Time| (t.ticks() / 30000 % 3) as f64;
                let counter = spaced(
                    self.facts.own(i).filter(|h| h.kind.stellar()).map(|h| h.at),
                    12000,
                )
                .find(|&p| within(p, at, 12000));
                fields!(state:phase(at.time),counterpoint_active:flag(counter.is_some()),counterpoint_state:counter.map_or(0.,|p|phase(p.time)+1.),rate:1.,counterpoint_rate:1.)
            }
            "SilverLight" => {
                fields!(stacks:role.casts(Skill).filter(|&p|within(p,at,12000)).count().min(2) as f64)
            }
            "Emberwell" | "EchoesOfTheHeart" | "BladeOfAtonement" => {
                let stellar = self
                    .facts
                    .own(i)
                    .any(|h| h.kind.stellar() && within(h.at, at, 12000));
                fields!(reaction_active:flag(react(12000)),stellar_active:flag(stellar),reaction_rate:1.,stellar_rate:1.)
            }
            "StarsealedEdict" => {
                let start = role.cast(Skill, at, 20000);
                let count = start.map_or(0, |s| {
                    self.facts
                        .reactions
                        .iter()
                        .filter(|h| s < h.at && h.at < at)
                        .count()
                        .min(3)
                });
                fields!(skill_active:flag(start.is_some()),stacks:count as f64,radiance:flag(compiled.special_at(at).is_some_and(|s| s.radiance)))
            }
            "WintersHeavyHeart" => {
                fields!(cryo_count:counts(Element::Cryo),electro_count:counts(Element::Electro),radiance:flag(compiled.special_at(at).is_some_and(|s|s.radiance)),rate:1.)
            }
            "NewBough" => {
                let hits = role
                    .hits
                    .iter()
                    .filter(|h| role.casts(Skill).any(|c| within(c, h.at, 12000)))
                    .map(|h| h.at);
                fields!(stacks:spaced(hits,1000).filter(|&p|within(p,at,6000)).count().min(3) as f64,radiance:flag(compiled.special_at(at).is_some_and(|s|s.radiance)),rate:1.)
            }
            "SongOfTheVigil" => {
                fields!(stellar_active:flag(self.facts.own(i).any(|h|h.kind.stellar() && within(h.at,at,12000))),rate:1.,energy_rate:0.)
            }
            "Silverdawn" => fields!(silverdawn:flag(self.facts.silverdawn(i,at))),
            "TorrentsOfSpring" => fields!(standard_active:0.,stellar_hit:0.),
            "PrototypeCrescent"
            | "SharpshootersOath"
            | "WindAndSong"
            | "SturdyBone"
            | "SapwoodBlade"
            | "ForestRegalia"
            | "Moonpiercer"
            | "FreedomSworn"
            | "SongOfBrokenPines"
            | "WolfsGravestone"
            | "WanderingEvenstar"
            | "XiphosMoonlight"
            | "MakhairaAquamarine"
            | "CranesEchoingCall"
            | "ToukabouShigure"
            | "UrakuMisugiri"
            | "LionsRoar"
            | "CoolSteel"
            | "DragonsBane"
            | "Rainslasher"
            | "MagicGuide"
            | "BloodstainedGreatsword" => fields!(rate:0.),
            "WavebreakersFin" | "MouunsMoon" | "Akuoumaru" => fields!(energy:0.),
            "FlowerWreathedFeathers" => fields!(stack:0.),
            _ => Err(Failure::unsupported("equipment.timing", n)),
        }
    }
}
