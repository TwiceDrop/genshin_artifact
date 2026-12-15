use super::{stellar::{Reaction,Strike},Conversion,Formula,Prepared};
use crate::{
    input::{Character,Config,Input,Skill},
    panel::{Panel,Stat::*},
    timeline::Element,Failure,Result,
};

fn config(c:&Character)->Result<Config<'_>> {
    Config::read(&c.params,&c.name,"character.params",&["talent2_rate","enhanced_state","c1_reaction_active"])
}

pub(super) fn conversion(c:&Character)->Result<Conversion> {
    let cfg=config(c)?;
    Ok(Conversion::Mizuki{
        enhanced:cfg.flag("enhanced_state")?,
        c6:c.constellation>=6,
        e_bonus:0.00018+0.00003*c.skill2 as f64,
    })
}

pub(super) fn passives(c:&Character,p:&mut Panel)->Result<()> {
    let cfg=config(c)?;
    if c.talent2(){
        p.add("YumemizukiMizuki.talent2_rate",ElementalMastery,100.*cfg.number("talent2_rate")?);
    }
    if c.constellation>=2&&cfg.flag("enhanced_state")?{
        p.add("YumemizukiMizuki.C2",ResMinusAnemo,0.2);
    }
    if c.constellation>=6{
        p.add("YumemizukiMizuki.C6",StellarSwirlCritRate,0.1);
        p.add("YumemizukiMizuki.C6",StellarSwirlCritDamage,0.2);
    }
    Ok(())
}

pub(super) fn convert(p:&mut Panel,enhanced:bool,c6:bool,e_bonus:f64){
    let source=p[ElementalMastery];
    if enhanced{
        p.add("YumemizukiMizuki.enhanced_state",ElementalMasteryExtra,source*0.1);
        if c6{
            let excess=(source-500.).clamp(0.,500.);
            p.add("YumemizukiMizuki.C6",CriticalRate,excess*0.0004);
            p.add("YumemizukiMizuki.C6",CriticalDamage,excess*0.0016);
        }
    }
    // E reads total EM. The two conversions above use convertible EM only.
    p.add("YumemizukiMizuki.E",StellarSwirlBonus,(source+p[ElementalMasteryExtra])*e_bonus);
}

pub(super) fn prepare(input:&Input,skill:&Skill)->Result<Prepared>{
    if skill.config!="NoConfig"{return Err(Failure::unsupported("skill.config",&skill.config));}
    // The C1 reaction-only flat (5.5 EM) is independent of both direct skills.
    let (name,ratio)=match skill.index{
        14=>("TalentStellarSwirl",10.),
        15 if input.character.constellation>=1=>("C1StellarSwirl",4.),
        15=>return Err(Failure::new("input","character.constellation","C1StellarSwirl requires C1")),
        _=>return Err(Failure::unsupported("skill.index",skill.index)),
    };
    let element=Element::Anemo;
    Ok(Prepared{name,element,kind:"damage",formula:Formula::Stellar(Strike{
        reaction:Reaction::Swirl,ratio,element,stat:ReactionMastery,
        extra_cd:0.,target_res:input.resistance(element),base_atk_ratio:0.,skill_bonus:0.,
    })})
}
