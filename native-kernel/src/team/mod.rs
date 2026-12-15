//! A compiled rotation owns the resource history. Bind immutable skills once
//! per path, then evaluate the same contacts against each set of artifacts.
mod lunar;
mod resonance;
mod freeze;
mod health;

pub use health::{Health,Healing};

use crate::{
    equipment::Loadout,
    error::finite,
    hit::Bound,
    input::{Input,Skill},
    panel::{pieces,Panel,Piece,Stat::*},
    rotation::{catalog,Compiled,Roll,Rotation,Segment},
    special::{Contributor,Damage,Impact,ImpactKind,SpecialKind},
    timeline::{Element,Event,EventKind,ManualReaction,Position,Time},
    Failure,Result,
};
use serde::{Deserialize,Serialize};
use serde_json::json;

#[derive(Clone,Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Team{
    pub rotation:Rotation,
    pub profiles:[Input;4],
}

#[derive(Clone,Debug,Serialize)]
pub struct Hit{
    pub action:String,
    pub part:String,
    pub at:Position,
    pub snapshot:Option<Position>,
    pub index:Option<usize>,
    pub role:usize,
    pub target:usize,
    pub element:Element,
    pub damage:Damage,
    pub health:Health,
}

#[derive(Clone,Debug,Serialize)]
pub struct Report{
    pub dps:f64,
    pub damage:f64,
    pub contributions:[f64;4],
    pub critical:[f64;4],
    pub non_critical:[f64;4],
    pub duration:f64,
    pub rolls:Vec<Roll>,
    pub hits:Vec<Hit>,
    pub heals:Vec<Healing>,
}

enum Kind{
    Character{segment:usize,bound:Vec<Bound>},
    Special,
}
struct Contact{event:usize,kind:Kind}

pub(crate) struct Plan<'a>{
    team:&'a Team,
    compiled:Compiled,
    loadouts:Vec<Loadout>,
    contacts:Vec<Contact>,
    elements:[Element;4],
    full_moon:bool,
    geo:resonance::Geo,
    healing:health::Bindings,
    refunds:Vec<bool>,
}

impl Team{
    fn validate(&self)->Result<()>{
        for (role,profile) in self.profiles.iter().enumerate(){
            let path=format!("team.profiles[{role}]");
            let c=&profile.character;
            let r=&self.rotation.characters[role];
            if (c.name.as_str(),c.constellation,c.level,c.ascend,c.skill1,c.skill2,c.skill3)
                !=(r.name.as_str(),r.constellation,r.level,r.ascend,r.skill1,r.skill2,r.skill3){
                return Err(Failure::new("input",format!("{path}.character"),"character, constellation, level and talents must match rotation"));
            }
            if !profile.buffs.is_empty(){
                return Err(Failure::new("input",format!("{path}.buffs"),"team buffs must come from resolved events"));
            }
            if !matches!(c.name.as_str(),"Zibai"|"Linnea"|"Illuga"|"Columbina"|"Skirk"|"Mona"|"Vodyanitsa"|"Escoffier"|"Furina"){
                return Err(Failure::unsupported(format!("{path}.character.name"),&c.name));
            }
        }
        Ok(())
    }
}

fn branch(input:&Team,s:&Segment)->Result<&'static str>{
    if let Some(model)=s.model.as_deref(){
        return match model{
            "direct.lunarCrystallize"=>Ok("direct_mooncrystallize"),
            _=>Err(Failure::unsupported("damage_model",model)),
        };
    }
    let choice=input.rotation.selections.iter().find(|a|a.action==s.action&&a.part==s.part);
    Ok(if choice.is_some_and(|a|a.reactions.contains(&ManualReaction::Melt)){"melt"}
        else if choice.is_some_and(|a|a.reactions.contains(&ManualReaction::Vaporize)){"vaporize"}
        else{"normal"})
}

impl<'a> Plan<'a>{
    pub(crate) fn prepare(team:&'a Team,refunds:&[bool])->Result<Self>{
        team.validate()?;
        let compiled=team.rotation.compile_with_refunds(refunds).map_err(|e|Failure::new("rotation","team.rotation",e))?;
        if compiled.end==Time::default(){
            return Err(Failure::new("team","rotation.duration","DPS requires a positive duration"));
        }
        let roles=team.rotation.characters.each_ref().map(|c|&catalog()[&c.name]);
        let elements=roles.map(|r|r.element);
        let full_moon=roles.iter().filter(|r|r.moonsign).count()>=2;
        let mut profiles=team.profiles.clone();
        let mut loadouts=Vec::with_capacity(4);
        for (role,profile) in profiles.iter_mut().enumerate(){
            profile.character.skill2=team.rotation.team_skill2(role,&elements);
            let name=&profile.character.name;
            profile.character.params=match name.as_str(){
                "Zibai"|"Linnea"|"Illuga"|"Columbina"=>crate::rotation::lunar::neutral(name,&elements),
                _=>crate::rotation::freeze::neutral(name),
            };
            loadouts.push(Loadout::prepare(profile,false).map_err(|e|e.at(format!("team.profiles[{role}]")))?);
        }
        let healing=health::Bindings::prepare(&profiles,&compiled)?;
        let mut contacts=Vec::with_capacity(compiled.segments.len());
        for (event,e) in compiled.replay.events.iter().enumerate(){
            let kind=if e.is_character_hit(){
                let segment=compiled.segments.iter().position(|s|s.action==e.action&&s.part==e.part&&s.at==e.at&&s.targets==e.targets)
                    .ok_or_else(||Failure::new("team",&e.id,"missing resolved damage segment"))?;
                let s=&compiled.segments[segment];
                let profile=&mut profiles[s.role];
                profile.character.params=s.params.clone();
                let name=&profile.character.name;
                if name=="Skirk"{
                    profile.character.skill1=s.state["skill1"].as_u64().map_or(team.profiles[s.role].character.skill1,|n|n as usize);
                }
                if name=="Vodyanitsa"&&s.index==11{
                    profile.character.params["Vodyanitsa"]["song_active"]=json!(compiled.covered("vodySong",s.at));
                }
                let salon=name=="Furina"&&s.state.get("hpDrain").is_some();
                let mut skill=Skill{index:s.index,config:if s.config==json!({}){json!("NoConfig")}else{s.config.clone()}};
                let reaction=branch(team,s)?;
                let mut bound=Vec::with_capacity(if salon{5}else{1});
                for n in 0..if salon{5}else{1}{
                    if salon{skill.config["Furina"]["hp_above50_count"]=json!(n);}
                    let initial=if matches!(reaction,"vaporize"|"melt"){"normal"}else{reaction};
                    let mut hit=Bound::bind(profile,&skill,initial).map_err(|err|err.at(format!("team.contacts[{}]",e.id)))?;
                    if let Bound::Catalog(h)=&mut hit{
                        h.for_team(profile,s.element,reaction,s.state["ratio"].as_f64(),s.state["hpRatioBonus"].as_f64().unwrap_or(0.),s.talent_share)?;
                    }
                    bound.push(hit);
                }
                Kind::Character{segment,bound}
            }else if matches!(&e.kind,EventKind::Special(SpecialKind::Hit(_))){Kind::Special}
            else{continue;};
            contacts.push(Contact{event,kind});
        }
        let geo=resonance::Geo::new(&compiled,&elements);
        Ok(Self{team,compiled,loadouts,contacts,elements,full_moon,geo,healing,refunds:refunds.to_vec()})
    }
    fn role(&self,name:&str)->Option<usize>{
        self.team.rotation.characters.iter().position(|c|c.name==name)
    }
    fn panels(&self,base:&[Panel;4],at:Position,hp:Health)->Result<[Panel;4]>{
        let mut panels=base.clone();
        self.geo.panels(&self.compiled,&mut panels,at);
        self.freeze_panels(&mut panels,at,hp);
        self.lunar_panels(&mut panels,at)?;
        self.song_transfer(&mut panels,at)?;
        Ok(panels)
    }
    fn special(&self,base:&[Panel;4],e:&Event,hit:&Impact,hp:&health::History)->Result<Vec<crate::special::Contribution>>{
        let mut panels=self.panels(base,hit.snapshot,hp.at(hit.snapshot))?;
        let source=panels.clone();
        for (role,p) in panels.iter_mut().enumerate(){
            self.lunar_hit(p,&source,role,hit.snapshot,e.at,None,0,hit.element(),true);
            p.finish()?;
        }
        Ok(hit.contributions(&e.targets,e.at,
            |role,_,_|Contributor{
                actor_id:&self.team.rotation.axis.members[role].slot,
                level:self.team.profiles[role].character.level,
                defense:panels[role][DEF],
                modifiers:lunar::modifiers(&panels[role]),
            },
            |role,target,element,at|self.team.profiles[role].resistance(element)-panels[role][ResMinusBase]-panels[role][crate::panel::elements(element).1]-self.geo.shred(target,at)))
    }
    fn base(&self,artifacts:&[Vec<Piece>;4])->Result<[Panel;4]>{
        let mut base=std::array::from_fn(|_|Panel::new(false));
        for (i,gear) in artifacts.iter().enumerate(){
            let refs:Vec<_>=gear.iter().collect();
            base[i]=self.loadouts[i].equip(&refs,None).map_err(|e|e.at(format!("team.profiles[{i}]")))?;
            if self.elements.iter().filter(|&&e|e==Element::Hydro).count()>=2{
                base[i].add("Hydro resonance",HPPercentage,0.25);
                base[i].finish()?;
            }
        }
        Ok(base)
    }
    pub(crate) fn constraint_panels(&self,artifacts:&[Vec<Piece>;4])->Result<[Panel;4]>{
        self.panels(&self.base(artifacts)?,Position{time:Time::default(),root:i32::MIN,order:i32::MIN,step:0},Health::default())
    }
    pub(crate) fn score(&self,artifacts:&[Vec<Piece>;4],detail:bool)->Result<Report>{
        let base=self.base(artifacts)?;
        let history=self.health(&base,detail)?;
        let mut hits=Vec::new();
        let mut contributions=[0.;4];
        let mut critical=[0.;4];
        let mut non_critical=[0.;4];
        for contact in &self.contacts{
            let e=&self.compiled.replay.events[contact.event];
            let health=history.at(e.at);
            let mut add=|role:usize,target,index,snapshot,element,damage:Damage|{
                contributions[role]+=damage.expectation;
                critical[role]+=damage.critical;
                non_critical[role]+=damage.non_critical;
                if detail{
                    hits.push(Hit{action:e.action.clone(),part:e.part.clone(),at:e.at,snapshot,role,index,target,element,damage,health});
                }
            };
            match &contact.kind{
                Kind::Character{segment,bound}=>{
                    let s=&self.compiled.segments[*segment];
                    let at=s.snapshot.unwrap_or(s.at);
                    let source=self.panels(&base,at,history.at(at))?;
                    let bound=if bound.len()==1{&bound[0]}else{&bound[history.eligible(&s.action,&s.part)?]};
                    for (j,status) in e.before.iter().enumerate(){
                        let mut p=source[s.role].clone();
                        self.freeze_hit(&mut p,&source,s,e,j,health);
                        self.lunar_hit(&mut p,&source,s.role,at,s.at,Some(s),j,s.element,s.model.as_deref()==Some("direct.lunarCrystallize"));
                        p.add("resonance",CriticalRate,status.resonance_crit+status.blizzard_crit);
                        p.add("omen",BonusBase,status.omen_bonus);
                        p.add("superconduct",ResMinusPhysical,status.physical_res_minus);
                        p.add("overload",ResMinusElectro,status.pyro_electro_res_minus);
                        p.add("overload",ResMinusPyro,status.pyro_electro_res_minus);
                        p.add("Geo resonance",ResMinusGeo,self.geo.shred(status.target,s.at));
                        p.finish()?;
                        let damage=bound.calculate(&p).map_err(|err|err.at(&e.id))?;
                        add(s.role,status.target,Some(s.index),s.snapshot,s.element,damage);
                    }
                }
                Kind::Special=>{
                    let EventKind::Special(SpecialKind::Hit(hit))=&e.kind else{unreachable!()};
                    if hit.kind!=ImpactKind::Harmony{return Err(Failure::unsupported("team.impact",format!("{:?}",hit.kind)));}
                    for contribution in self.special(&base,e,hit,&history)?{
                        add(contribution.role,contribution.target,None,Some(hit.snapshot),hit.element(),contribution.damage);
                    }
                }
            }
        }
        let damage=finite("team","damage",contributions.iter().sum())?;
        let duration=self.compiled.end.seconds();
        let dps=finite("team","dps",damage/duration)?;
        Ok(Report{damage,dps,duration,contributions,critical,non_critical,hits,rolls:history.rolls,heals:history.heals})
    }
}

pub fn evaluate(team:&Team,refunds:&[bool])->Result<Report>{
    let plan=Plan::prepare(team,refunds)?;
    let mut artifacts=std::array::from_fn(|_|Vec::new());
    for (i,profile) in team.profiles.iter().enumerate(){
        artifacts[i]=pieces(&profile.artifacts).map_err(|e|e.at(format!("team.profiles[{i}]")))?;
    }
    plan.score(&artifacts,true)
}
