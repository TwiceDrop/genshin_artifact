//! Skill-specific healing and direct star/lunar damage. Skill selection and
//! talent levels are invariant. Conversions belong to each candidate panel.
use crate::{
    error::finite,
    input::{Character,Config,Input,Skill},
    panel::{Panel,Stat::*},
    special::{direct_damage_with_base_addend,Damage,DirectKind,Modifiers},
    timeline::Element,
    Failure,Result,
};
use serde_json::{json,Value};

mod healing;
mod lauma;
mod mitya;
mod mizuki;
mod odette;
mod ordinary;
mod qiqi;
mod sandrone;
mod stellar;
mod tables;
mod traveler;
mod yae;

fn count(cfg:&Config<'_>,role:&str,key:&str,max:u8)->Result<u8>{
    let value=cfg.number(key)?;
    if value.fract()!=0.||!(0.0..=f64::from(max)).contains(&value){
        return Err(Failure::unsupported(format!("character.params.{role}.{key}"),value));
    }
    Ok(value as u8)
}

#[derive(Clone,Debug,PartialEq)]
pub(crate) enum Conversion {
    Mizuki{enhanced:bool,c6:bool,e_bonus:f64},
    Lauma{base:bool,skill:bool},
    Sandrone{base:bool,mastery:bool},
    Odette{mode:u8},
    Traveler{mode:u8,mastery:bool},
    Yae,
    Mitya,
}

impl Conversion {
    pub(crate) fn apply(&self,p:&mut Panel) {
        match self {
            Self::Mizuki{enhanced,c6,e_bonus}=>mizuki::convert(p,*enhanced,*c6,*e_bonus),
            Self::Lauma{base,skill}=>{
                if *base{p.add("Lauma.talent1_active",EnhanceMoonbloomBase,(p[ElementalMastery]*0.000175).min(0.14));}
                if *skill{p.add("Lauma.A4",BonusElementalSkill,(p[ElementalMastery]*0.0004).min(0.32));}
            }
            Self::Sandrone{base,mastery}=>sandrone::convert(p,*base,*mastery),
            Self::Odette{mode}=>odette::convert(p,*mode),
            Self::Traveler{mode,mastery}=>traveler::convert(p,*mode,*mastery),
            Self::Yae=>p.add("YaeMiko.A4",BonusElementalSkill,p[ReactionMastery]*0.0015),
            Self::Mitya=>p.add("Mitya.stellar",StellarConductBaseBonus,(p[ReactionMastery]*0.00028).clamp(0.,0.14)),
        }
    }
}

pub(crate) fn conversion(c:&Character)->Result<Option<Conversion>> {
    Ok(match c.name.as_str() {
        "YumemizukiMizuki"=>Some(mizuki::conversion(c)?),
        "Lauma"=>Some(Conversion::Lauma{base:lauma::config(c)?.flag("talent1_active")?,skill:c.talent2()}),
        "Sandrone"=>Some(sandrone::conversion(c)?),
        "Odette"=>Some(Conversion::Odette{mode:odette::mode(c)?}),
        "AetherCryo"|"LumineCryo"=>Some(Conversion::Traveler{mode:traveler::mode(c)?,mastery:c.talent2()}),
        "YaeMiko" if c.talent2()=>Some(Conversion::Yae),
        "Mitya"=>Some(Conversion::Mitya),
        _=>None,
    })
}

pub(crate) fn supports(role:&str)->bool {
    matches!(role,"Ifa"|"YumemizukiMizuki"|"Lauma"|"Sandrone"|"Odette"|"AetherCryo"|"LumineCryo"|"YaeMiko"|"Qiqi"|"Mitya")
}

pub(crate) fn passives(c:&Character,p:&mut Panel)->Result<()> {
    match c.name.as_str() {
        "Ifa"=>{
            let cfg=Config::read(&c.params,&c.name,"character.params",&["p3_active","c4_active","rescue_essentials"])?;
            if c.talent2() && cfg.flag("p3_active")? {
                p.add("Ifa.p3_active",ElementalMastery,80.);
            }
            if c.constellation>=4 && cfg.flag("c4_active")? {
                p.add("Ifa.c4_active",ElementalMastery,100.);
            }
        }
        "YumemizukiMizuki"=>mizuki::passives(c,p)?,
        "Lauma"=>lauma::passives(c,p)?,
        "Sandrone"=>sandrone::passives(c,p)?,
        "Odette"=>odette::passives(c,p)?,
        "AetherCryo"|"LumineCryo"=>traveler::passives(c,p)?,
        "Qiqi"=>qiqi::passives(c,p)?,
        "YaeMiko"=>yae::passives(c,p)?,
        "Mitya"=>mitya::passives(c,p)?,
        role=>return Err(Failure::unsupported("character.rules",role)),
    }
    Ok(())
}

pub(crate) fn index(role:&str,token:&str,branch:&str)->Option<usize>{
    Some(match (role,token,branch) {
        ("Ifa","EHeal","normal")=>8,
        ("YumemizukiMizuki","QHeal","normal")=>12,
        ("YumemizukiMizuki","C4ExtraHeal","normal")=>13,
        ("YumemizukiMizuki","TalentStellarSwirl","direct_stellarswirl")=>14,
        ("YumemizukiMizuki","C1StellarSwirl","direct_stellarswirl")=>15,
        ("Lauma","SkillHold2","direct_moonbloom")=>9,
        ("Lauma","C6Sanctuary","direct_moonbloom")=>10,
        ("Sandrone",_,"direct_stellarconduct"|"direct_stellarswirl")=>return sandrone::index(token,branch),
        ("Odette",_,"direct_stellarconduct"|"direct_stellarswirl")=>return odette::index(token,branch),
        ("AetherCryo"|"LumineCryo",_,"direct_stellarconduct"|"direct_stellarswirl")=>return traveler::index(token,branch),
        ("Qiqi","EHeal1","normal")=>13,
        ("Qiqi","EHeal2","normal")=>14,
        ("Qiqi","QHeal1","normal")=>18,
        ("Qiqi","QStellar","direct_stellarconduct")=>19,
        ("YaeMiko","A1LightningStellar","direct_stellarconduct")=>14,
        ("YaeMiko","A4LightningStellar","direct_stellarconduct")=>16,
        ("Mitya","GradientStellar","direct_stellarconduct")=>8,
        ("Mitya","OverflowStellar","direct_stellarconduct")=>12,
        ("Mitya","DetonationStellar","direct_stellarconduct")=>13,
        ("Mitya","C4Stellar","direct_stellarconduct")=>15,
        _=>return ordinary::index(role,token,branch),
    })
}

#[derive(Clone,Debug,PartialEq)]
pub(crate) struct Prepared {
    pub(crate) name:&'static str,
    pub(crate) element:Element,
    pub(crate) kind:&'static str,
    formula:Formula,
}

#[derive(Clone,Debug,PartialEq)]
enum Formula {
    Ordinary{hit:crate::hit::Hit,adjustment:crate::hit::Adjustment,fixed_atk_ratio:f64},
    Heal { stat:crate::panel::Stat,ratio:f64, fixed:f64 },
    Moonbloom { ratio:f64, prayer:f64, target_res:f64 },
    Stellar(stellar::Strike),
}

pub(crate) fn prepare(input:&Input,skill:&Skill,branch:&str)->Result<Prepared>{
    let c=&input.character;
    match (c.name.as_str(),branch) {
        ("Ifa","normal") if skill.index==8=>healing::prepare(c,skill),
        ("YumemizukiMizuki","normal") if matches!(skill.index,12|13)=>healing::prepare(c,skill),
        ("YumemizukiMizuki","direct_stellarswirl")=>mizuki::prepare(input,skill),
        ("Lauma","direct_moonbloom")=>lauma::prepare(input,skill),
        ("Sandrone","direct_stellarconduct"|"direct_stellarswirl")=>sandrone::prepare(input,skill,branch),
        ("Odette","direct_stellarconduct"|"direct_stellarswirl")=>odette::prepare(input,skill,branch),
        ("AetherCryo"|"LumineCryo","direct_stellarconduct"|"direct_stellarswirl")=>traveler::prepare(input,skill,branch),
        ("Qiqi","normal") if matches!(skill.index,13|14|18)=>qiqi::heal(c,skill),
        ("Qiqi","direct_stellarconduct")=>qiqi::prepare(input,skill,branch),
        ("YaeMiko","direct_stellarconduct")=>yae::prepare(input,skill,branch),
        ("Mitya","direct_stellarconduct")=>mitya::prepare(input,skill,branch),
        _=>ordinary::prepare(input,skill,branch),
    }
}

impl Prepared {
    pub(crate) fn evaluate(&self,p:&Panel)->Result<(Damage,Value)>{
        let mut detail=Value::Null;
        let d=self.compute(p,Some(&mut detail))?;
        Ok((d,detail))
    }

    pub(crate) fn calculate(&self,p:&Panel)->Result<Damage>{
        self.compute(p,None)
    }

    fn compute(&self,p:&Panel,detail:Option<&mut Value>)->Result<Damage>{
        let d=match self.formula {
            Formula::Ordinary{hit,mut adjustment,fixed_atk_ratio}=>{
                adjustment.flat+=fixed_atk_ratio*p[ATK];
                let (damage,breakdown)=hit.evaluate_adjusted(p,adjustment)?;
                if let Some(out)=detail{*out=json!(breakdown);}
                return Ok(damage);
            }
            Formula::Stellar(strike)=>strike.compute(p,detail),
            Formula::Heal {stat,ratio,fixed}=>{
                let scaling=p[stat]*ratio;
                let amount=(scaling+fixed)*(1.+p[HealingBonus]);
                if let Some(out)=detail {
                    *out=json!({"stat":stat,"value":p[stat],"ratio":ratio,"scaling":scaling,"fixed":fixed,"bonus":p[HealingBonus]});
                }
                Damage{non_critical:amount,critical:amount,expectation:amount}
            }
            Formula::Moonbloom{ratio,prayer,target_res}=>{
                let (cr,cd)=p.attack_crit(self.element);
                let stats=Modifiers{
                    mastery:p[ReactionMastery],
                    base_bonus:p[EnhanceMoonbloomBase],
                    reaction_bonus:p[EnhanceMoonReaction]+p[EnhanceMoonbloom],
                    multiplier:1.+p[MoonReactionDamageMultiplier],
                    flat:p[ReactionMastery]*prayer+p[ExtraDmgMoonbloom],
                    elevation:p[ElevateMoonbloom],
                    critical_rate:cr+p[CriticalMoonReaction]+p[CriticalMoonbloom],
                    critical_damage:cd+p[CriticalDamageMoonReaction]+p[CriticalDamageMoonbloom],
                };
                direct(DirectKind::LunarBloom,p[ReactionMastery],ratio,0.,stats,
                       target_res-p[ResMinusBase]-p[ResMinusDendro],detail)
            }
        };
        for (key,x) in [("expectation",d.expectation),("critical",d.critical),("non_critical",d.non_critical)] {
            finite("hit",key,x).map_err(|e|e.at(self.name))?;
        }
        Ok(d)
    }
}

fn direct(kind:DirectKind,stat:f64,ratio:f64,addend:f64,stats:Modifiers,res:f64,detail:Option<&mut Value>)->Damage{
    let scaling=stat*ratio;
    if let Some(out)=detail {
        *out=json!({"stat":stat,"ratio":ratio,"scaling":scaling,"coefficient":kind.coefficient(),"base_addend":addend,
            "mastery":stats.mastery,"base_bonus":stats.base_bonus,"reaction_bonus":stats.reaction_bonus,
            "mastery_bonus":6.*stats.mastery/(2000.+stats.mastery),"flat":stats.flat,
            "multiplier":stats.multiplier,"elevation":stats.elevation,
            "critical_rate":stats.critical_rate.clamp(0.,1.),"critical_damage":stats.critical_damage,
            "raw_resistance":res,"resistance":crate::reaction::resistance(res)});
    }
    direct_damage_with_base_addend(kind,scaling,addend,stats,res)
}
