use super::{count,stellar::{Reaction::Conduct,Strike},tables::*,Prepared};
use crate::{
    characters::SkillDef,
    input::{Character,Config,Input,Skill},
    panel::{Panel,Stat::*},
    special::{conduct_coefficient,element_bonus},
    timeline::Element,Failure,Result,
};

// Single-hit controls describe resources at the hit. Clocked beacon creation
// and consumption remain in special::Mitya, shared with the team timeline.
struct Core{mode:u8,beacons:u8,front:bool,crit:u8,field:Option<u8>}

fn core(c:&Character)->Result<Core>{
    let cfg=Config::read(&c.params,&c.name,"character.params",&["core_mode","beacons","crit_stacks","on_field","polestar","field_hits"])?;
    Ok(Core{
        mode:count(&cfg,&c.name,"core_mode",2)?,
        beacons:count(&cfg,&c.name,"beacons",5)?.min(if c.constellation>=1{5}else{4}),
        front:cfg.flag("on_field")?,
        crit:count(&cfg,&c.name,"crit_stacks",4)?,
        field:if cfg.flag("polestar")?{Some(count(&cfg,&c.name,"field_hits",12)?)}else{None},
    })
}

pub(super) fn passives(c:&Character,p:&mut Panel)->Result<()>{
    let core=core(c)?;
    p.add("Mitya.base",ElementalMastery,100.);
    if c.talent1()&&core.mode==1{p.add("Mitya.A1",ElementalMastery,30.*f64::from(core.beacons));}
    if c.talent2(){p.add("Mitya.A4",CriticalRate,0.05*f64::from(core.crit));}
    if c.constellation>=1&&core.mode!=0&&core.front{p.add("Mitya.C1",CriticalDamage,0.4);}
    if c.constellation>=2&&core.mode!=0{
        if core.mode==1{p.add("Mitya.C2",ElementalMastery,123.);}
        else if core.front{p.add("Mitya.C2",ElementalMastery,234.);}
        if core.field.is_some(){
            p.add("Mitya.C2",ResMinusElectro,0.2);
            p.add("Mitya.C2",ResMinusCryo,0.2);
        }
    }
    if c.constellation>=6{p.add("Mitya.C6",StellarConductElevation,0.2);}
    if let Some(hits)=core.field{
        p.add("Mitya.polestar",StellarConductBaseMultiplier,conduct_coefficient(hits,false)-1.);
        p.add("Mitya.polestar",ElectroBonus,element_bonus(hits));
        p.add("Mitya.polestar",CryoBonus,element_bonus(hits));
    }
    Ok(())
}

pub(super) fn ordinary(c:&Character,skill:&Skill,def:&mut SkillDef)->Result<()>{
    let state=core(c)?;
    match skill.index{
        7 if state.mode!=2||state.beacons==0=>return Err(inactive(skill.index)),
        11 if state.mode!=1=>return Err(inactive(skill.index)),
        11 if c.constellation>=6=>def.atk*=1.15,
        14=>def.em=MITYA_BURST_EM[c.skill3],
        _=>(),
    }
    Ok(())
}

fn inactive(idx:usize)->Failure{
    Failure::new("input","character.params.Mitya",format!("Mitya[{idx}] inactive with this core, beacon count or constellation"))
}

pub(super) fn prepare(input:&Input,skill:&Skill,branch:&str)->Result<Prepared>{
    if skill.config!="NoConfig"{return Err(Failure::unsupported("skill.config",&skill.config));}
    let c=&input.character;
    let state=core(c)?;
    let (name,ratio)=match skill.index{
        8 if state.mode==2&&state.beacons>0=>("GradientStellar",GRADIENT[c.skill1]),
        12 if state.mode==1=>("OverflowStellar",OVERFLOW[c.skill2]),
        13 if state.mode==1&&state.beacons>0=>("DetonationStellar",DETONATION[c.skill2]*f64::from(state.beacons)),
        15 if state.mode!=0&&c.constellation>=4=>("C4Stellar",3.),
        8|12|13|15=>return Err(inactive(skill.index)),
        idx=>return Err(Failure::unsupported("skill.index",idx)),
    };
    let bonus=if state.mode==1&&c.constellation>=6{1.15}else{1.};
    let mut strike=Strike::from_atk(input,Conduct,Element::Electro,ratio*bonus);
    strike.stat=ReactionMastery;
    strike.prepare(name,branch)
}
