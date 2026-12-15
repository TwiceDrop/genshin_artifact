//! The search, explicit candidate batches and independent numeric backends
//! consume the same temporally resolved reports.
use super::{catalog::Catalog,probability,TeamIds};
use crate::{
    error::finite,
    panel::{Panel,Piece},
    search::filters::InventoryItem,
    team::{self,Plan,Report,Team},
    Failure,Result,SearchControl,SearchProgress,
};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::{collections::HashMap,sync::atomic::Ordering};

#[derive(Clone,Debug,Default,PartialEq,Serialize)]
pub(crate) struct Summary{
    pub damage:f64,
    pub dps:f64,
    pub duration:f64,
    pub contributions:[f64;4],
    pub critical:[f64;4],
    pub non_critical:[f64;4],
    pub branches:usize,
    pub probability_mass:f64,
}

impl Summary{
    fn add(&mut self,weight:f64,report:&Report){
        self.branches+=1;
        self.probability_mass+=weight;
        self.duration+=weight*report.duration;
        for i in 0..4 {
            self.contributions[i]+=weight*report.contributions[i];
            self.critical[i]+=weight*report.critical[i];
            self.non_critical[i]+=weight*report.non_critical[i];
        }
    }

    fn finish(mut self)->Result<Self>{
        self.damage=finite("joint","damage",self.contributions.iter().sum())?;
        self.dps=finite("joint","dps",self.damage/self.duration)?;
        finite("joint","critical",self.critical.iter().sum())?;
        finite("joint","non_critical",self.non_critical.iter().sum())?;
        Ok(self)
    }
}

#[derive(Serialize)]
pub(crate) struct WeightedReport {
    pub weight:f64,
    pub report:Report,
}

fn integrate(
    evaluate:impl FnMut(&[bool])->Result<Report>,
    detail:bool,
    stop:impl Fn()->bool,
)->Result<Option<(Summary,Vec<WeightedReport>)>>{
    let mut result=Summary::default();
    let mut paths=Vec::new();
    let complete=probability::visit(evaluate,|report|&report.rolls,|weight,report|{
        result.add(weight,&report);
        if detail{paths.push(WeightedReport{weight,report});}
        Ok(())
    },stop)?;
    if complete{Ok(Some((result.finish()?,paths)))}else{Ok(None)}
}

/// Plans contain the rotation and bound skills only. Every score reads a
/// fresh candidate panel, probability history and event eligibility.
pub(crate) struct Evaluator<'a>{
    team:&'a Team,
    plans:HashMap<Vec<bool>,Plan<'a>>,
}

impl<'a> Evaluator<'a>{
    pub fn new(team:&'a Team)->Result<Self>{
        let mut plans=HashMap::new();
        plans.insert(Vec::new(),Plan::prepare(team,&[])?);
        Ok(Self{team,plans})
    }

    fn plan(&mut self,path:&[bool])->Result<&Plan<'a>>{
        if !self.plans.contains_key(path){
            self.plans.insert(path.to_vec(),Plan::prepare(self.team,path)?);
        }
        Ok(&self.plans[path])
    }

    pub fn panels(&mut self,gear:&[Vec<Piece>;4])->Result<[Panel;4]>{
        self.plan(&[])?.constraint_panels(gear)
    }

    pub fn score(&mut self,gear:&[Vec<Piece>;4])->Result<Summary>{
        Ok(self.stoppable(gear,false,||false)?.unwrap().0)
    }

    pub fn details(&mut self,gear:&[Vec<Piece>;4])->Result<(Summary,Vec<WeightedReport>)>{
        Ok(self.stoppable(gear,true,||false)?.unwrap())
    }

    pub(super) fn stoppable(&mut self,gear:&[Vec<Piece>;4],detail:bool,stop:impl Fn()->bool)
        ->Result<Option<(Summary,Vec<WeightedReport>)>>{
        integrate(|path|self.plan(path)?.score(gear,detail),detail,stop)
    }
}

/// Re-bind through the independent single-team entry, including the
/// original artifacts. No cached rotation plan is reused here.
pub(super) fn reference(team:&Team)->Result<(Summary,Vec<WeightedReport>)>{
    Ok(integrate(|path|team::evaluate(team,path),true,||false)?.unwrap())
}

pub(super) fn compare(batch:&Summary,direct:&Summary,ids:&TeamIds)->Result<()>{
    if batch!=direct{
        return Err(Failure::new("compare",format!("candidate{ids:?}"),
            format!("batch {batch:?} differs from detail {direct:?}")));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BatchRequest{
    team:Team,
    inventory:Vec<InventoryItem>,
    candidates:Vec<TeamIds>,
    #[serde(default)]
    detail:bool,
    #[serde(default)]
    verify:bool,
}

impl BatchRequest{
    pub(crate) fn run(&self,control:&SearchControl<'_>)->Result<Value>{
        let catalog=Catalog::new(&self.inventory)?;
        let mut evaluator=Evaluator::new(&self.team)?;
        let mut progress=SearchProgress{candidates:self.candidates.len(),..SearchProgress::default()};
        (control.progress)(progress);
        let stop=||control.cancelled.load(Ordering::Acquire);
        let mut rows=Vec::new();
        for (index,ids) in self.candidates.iter().enumerate(){
            if stop(){break;}
            let field=|e:Failure|e.at(format!("candidates[{index}]"));
            let gear=catalog.select(ids).map_err(field)?;
            let Some((summary,paths))=evaluator.stoppable(&gear,self.detail,stop).map_err(field)? else{break};
            if self.verify{
                let (direct,events)=reference(&catalog.team(&self.team,ids)).map_err(field)?;
                compare(&summary,&direct,ids)?;
                if self.detail && json!(paths)!=json!(events){
                    return Err(Failure::new("compare",format!("candidates[{index}].paths"),
                        "event reports differ from direct replay"));
                }
            }
            let mut row=json!(summary);
            row["ids"]=json!(ids);
            if self.detail{row["paths"]=json!(paths);}
            rows.push(row);
            progress.evaluated+=1;
            progress.covered+=1;
            progress.matched+=1;
            if progress.covered%32==0 && progress.covered<progress.candidates{
                (control.progress)(progress);
            }
        }
        progress.complete=progress.evaluated==progress.candidates;
        progress.cancelled=!progress.complete && stop();
        (control.progress)(progress);
        let mut out=json!(progress);
        out["verified"]=json!(if self.verify{progress.evaluated}else{0});
        out["rows"]=Value::Array(rows);
        Ok(out)
    }
}
