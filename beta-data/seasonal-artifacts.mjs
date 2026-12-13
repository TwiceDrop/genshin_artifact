import characters from '../src/assets/_gen_character.js';
import {artifactSlotPools} from './artifact-build-search.mjs';
import {effect} from './team-engine/rule-utils.mjs';
import {trackOptimizationBatches} from './optimizer-progress.mjs';

export const EPOCHAL_ADVENT='EpochalAdvent';
export const EMPYREAN_SOJOURN='EmpyreanSojourn';
export const isSeasonalArtifact=name=>name===EPOCHAL_ADVENT||name===EMPYREAN_SOJOURN;
export const SEASONAL_ARTIFACT_BONUSES=[
 {set:EPOCHAL_ADVENT,pieces:2,label:'肇史之遗2',values:{ATKPercentage:.18}},
 {set:EMPYREAN_SOJOURN,pieces:2,label:'遥天奉翠华引2',values:{Recharge:.2}},
 {set:EMPYREAN_SOJOURN,pieces:4,label:'遥天奉翠华引4',values:{BonusElementalSkill:.25,BonusElementalBurst:.25}},
];

const setCategory=artifact=>isSeasonalArtifact(artifact?.set_name)?artifact.set_name:'';
const nativeArtifact=artifact=>setCategory(artifact)?{...artifact,set_name:'Empty'}:artifact;

function setCounts(artifacts){
 const counts={};
 for(const artifact of artifacts){
  const set=setCategory(artifact);
  if(set)counts[set]=(counts[set]??0)+1;
 }
 return counts;
}

function setBuffs(input,counts){
 const buffs=[...(input.buffs??[])];
 if(input.team_effects?.artifact_axis)return buffs;
 for(const {set,pieces,label,values} of SEASONAL_ARTIFACT_BONUSES)
  if(counts[set]>=pieces)buffs.push(effect(label,values));
 const coverage=(input.artifacts_config??input.artifact_config)?.config_epochal_advent?.rate??0;
 if(counts[EPOCHAL_ADVENT]>=4&&coverage>0){
  // These stellar hits have a fixed element. Normal attack infusion only
  // affects the native kernel's per-hit use of CriticalCryo.
  const element=characters[input.character.name]?.element;
  const crit=.2*Math.min(1,coverage);
  buffs.push(effect('肇史之遗4·不灭明光',{CriticalCryo:crit,
   ...(element==='Cryo'?{StellarConductCritRate:crit,StellarSwirlCritRate:crit}:{})}));
 }
 return buffs;
}

function prepare(input){
 if(!input?.character||!input.artifacts?.some(a=>setCategory(a)))return input;
 return {...input,artifacts:input.artifacts.map(nativeArtifact),buffs:setBuffs(input,setCounts(input.artifacts))};
}

// The published optimizer counts the sets it knows. Partition by each new set's
// membership so its bonuses are constant within each native search.
const neutralSets=['PrayersForDestiny','PrayersForIllumination','PrayersForWisdom','PrayersToSpringtime'];
function* candidateGroups(candidates,filter,carrier){
 const bySlot=artifactSlotPools(candidates,filter).map(pool=>{
  const groups=new Map();
  for(const artifact of pool){
   const name=setCategory(artifact);
   if(!groups.has(name))groups.set(name,[]);
   groups.get(name).push(name?{...artifact,set_name:carrier}:artifact);
  }
  return groups;
 });
 function* select(index,counts,pools){
  if(index===bySlot.length){
   yield {counts,pools};
   return;
  }
  for(const [name,pieces] of bySlot[index]){
   const next=name?{...counts,[name]:(counts[name]??0)+1}:counts;
   yield* select(index+1,next,[...pools,pieces]);
  }
 }
 yield* select(0,{},[]);
}

const requestedSets=mode=>mode?.Set22??[mode?.Set4??mode?.Set2].filter(Boolean);
function nativeSetMode(mode,counts){
 const names=requestedSets(mode);
 if(!names.length)return mode;
 const required=mode.Set4!==undefined?4:2;
 if(names.some(name=>isSeasonalArtifact(name)&&(counts[name]??0)<required*names.filter(set=>set===name).length))return null;
 const native=names.filter(name=>!isSeasonalArtifact(name));
 if(native.length===names.length)return mode;
 return native.length?{Set2:native[0]}:'Any';
}

function optimize(fn,input,candidates,args){
 const results=[];
 const mode=input.constraint?.set_mode,requested=requestedSets(mode);
 // Empty pieces are skipped by native search. A prayer set has no scoring
 // modifiers, and the selected carrier never satisfies a native set constraint.
 const carrier=neutralSets.find(name=>!requested.includes(name));
 const searches=[];
 for(const {counts,pools} of candidateGroups(candidates,input.filter,carrier)){
  const setMode=nativeSetMode(mode,counts);
  if(setMode!==null)searches.push({counts,pools,setMode});
 }
 const startBatch=trackOptimizationBatches(searches);
 for(const [index,{counts,pools,setMode}] of searches.entries()){
  startBatch?.(index);
  const constraint=input.constraint&&{...input.constraint,set_mode:setMode};
  const buffs=setBuffs(input,counts);
  results.push(...fn({...input,constraint,buffs},pools.flat(),...args));
 }
 results.sort((a,b)=>b.value-a.value);
 return results.slice(0,100).map(result=>({...result,ratio:result.value/results[0].value}));
}

export function withSeasonalArtifacts(api){
 return Object.fromEntries(Object.entries(api).map(([name,Class])=>[name,
  new Proxy(Class,{get(target,method){
   const fn=Reflect.get(target,method);
   if(typeof fn!=='function')return fn;
   return (...args)=>{
    if(name==='OptimizeSingleWasm'&&method==='optimize'){
     const requested=requestedSets(args[0].constraint?.set_mode).some(isSeasonalArtifact);
     if(args[1]?.some(a=>setCategory(a)))return optimize(fn,args[0],args[1],args.slice(2));
     if(requested)return [];
    }
    if(name==='CommonInterface'&&method==='get_artifacts_rank_by_character'&&args[3]?.some(a=>setCategory(a))){
     args[3]=args[3].map(nativeArtifact);
     return fn(...args);
    }
    if(name==='DSLInterface'&&method==='run'){
     const [source,input,artifacts]=args;
     if(!artifacts?.some(a=>setCategory(a)))return fn(...args);
     const prepared=prepare({...input,artifacts});
     return fn(source,prepared,prepared.artifacts,...args.slice(3));
    }
    if(name==='PotentialInterface'&&method==='get_potential'&&args[0]?.some(a=>setCategory(a)))
     return fn(args[0].map(nativeArtifact),...args.slice(1));
    args[0]=prepare(args[0]);
    return fn(...args);
   };
  }})
 ]));
}
