import {normalizeEnemy} from './enemy-interface.mjs';
import {normalizeBonusInput} from './interface-contracts.mjs';
import {compileTeamDpsAxis} from './team-dps-rotation.mjs';
import {createEquipmentAxisRules,AUTO_EQUIPMENT_BUFFS} from './equipment-axis-rules.mjs';
import {compileEquipmentProcRules,createRuntimeEquipmentEvents} from './equipment-damage-events.mjs';
import {createEquipmentHealingDamage} from './equipment-healing-damage-rules.mjs';
import {createPortableHealth} from './team-dps-portable-health.mjs';
import {resolveCombatTimeline} from './team-engine/combat-runtime.mjs';
import {teamDpsBuffComposition,royalHit} from './team-dps-public-stats.mjs';
import {equipmentWeakpoint} from './equipment-combat-facts.mjs';
import {WIDSITH_THEMES,widsithTriggers} from './team-dps-weapon-options.mjs';
import {scalarMath,createTeamNumericRules} from './team-dps-numeric-rules.mjs';
import {normalizeTeamProfiles,createCharacterRules,characterRules} from './team-engine/registry.mjs';
import {equipmentHealingBase,equipmentRecipientHealing,equipmentObservesCritical} from './team-engine/equipment-healing.mjs';
import {createHitOutcomes} from './team-engine/hit-outcomes.mjs';
import {describeTeamBuffSources,describeCompiledTeamSources} from './team-dps-source-detail.mjs';
import {compileActionAxis} from './team-engine/timeline.mjs';
import {compileEffectPlan} from './team-engine/effect-plan.mjs';
import {createEffectState} from './team-engine/effect-state.mjs';
import {createEffectResolver} from './team-engine/effect-resolver.mjs';
import {hitTargets,scoredTargets} from './team-engine/hit-targets.mjs';
import {compareEvents,eventKey} from './team-engine/event-order.mjs';
import {createCharacterCombat} from './team-engine/character-combat.mjs';
import {observeProcHit,conditionProcClocks,ProcOutcomeRequired} from './team-engine/proc-outcomes.mjs';
import {combineTeamOutcomes} from './team-dps-outcome-results.mjs';
import {createHitResults} from './team-dps-hit-results.mjs';
import {createOutcomeChoices} from './team-engine/outcome-choices.mjs';
import {scaleTalentPart} from './team-engine/rule-utils.mjs';
import {compileDamageModels} from './team-engine/damage-models.mjs';
import {snapshotEvent,mergeSnapshotDamage} from './team-engine/stat-snapshot.mjs';
import {targetObservation} from './team-engine/hit-observation.mjs';
import {isMoonCrystallize,isStellarConduct,isStellarSwirl} from './team-engine/native-damage-fields.mjs';
import {transformativeReaction} from './team-engine/transformative-reactions.mjs';
import {createGleamBlessing} from './team-engine/moon-crystallize.mjs';
import {reactionLevelBase,nativeTransformativeBonus} from './team-engine/reaction-native.mjs';
import {nativeBackends,extensionLunarAttributes,normalizeNativeDamage,prepareNativeDamageEffects} from './team-engine/native-bindings.mjs';
import {visibleAtEnd} from './team-engine/completion-followups.mjs';
export const sum=x=>Object.values(x||{}).reduce((a,b)=>a+b,0);
const effect=(label,values)=>({name:'ExtensionEffect',config:{ExtensionEffect:{label,values}}});
// Only input-owned structure is shared. Candidate health, effects, reactions
// and character state are still created by each evaluator/run below.
export function prepareTeamDpsPlan(input,{compileRotation=input.team_dps.axis.format==='mona-action-axis'?compileActionAxis:compileTeamDpsAxis}={}){
 const profiles=normalizeTeamProfiles(input.single_interfaces);
 const rotation=compileRotation(input.team_dps.axis,profiles,input.team_dps,{runtime:true});
 const effectPlan=compileEffectPlan(profiles,rotation,input.team_dps);
 const equipmentPlan=compileEquipmentProcRules(profiles,input.team_dps);
 const damageModels=compileDamageModels(profiles);
 return {profiles,rotation,effectPlan,equipmentPlan,damageModels};
}
export function createTeamDpsEvaluator(api,input,execution={}){
 const m=execution.math||scalarMath;
 const {profiles,rotation,effectPlan,equipmentPlan,damageModels}=execution.plan??prepareTeamDpsPlan(input,execution);
 let plans=[{themes:{},labels:[]}];
 for(let r=0;r<input.single_interfaces.length;r++)if(input.single_interfaces[r].weapon.name==='TheWidsith'){
  const mode=input.team_dps.widsith_mode?.[r]??'average';
  const themes=mode==='average'?WIDSITH_THEMES.slice(1):WIDSITH_THEMES.filter(([key])=>key===mode);
  for(const trigger of widsithTriggers(rotation,r))plans=plans.flatMap(p=>themes.map(([theme,label])=>({themes:{...p.themes,[r]:[...(p.themes[r]||[]),theme]},labels:[...p.labels,`${Number(trigger.time.toFixed(2))}秒 ${label}`]})));
 }
 const branching=damageModels.randomOutcomes||equipmentPlan.some(rule=>rule&&rule.chance>0&&rule.chance<1)||profiles.some(p=>p.weapon.name==='TheBlackSword'||characterRules[p.character.name].randomHealth?.(p)||characterRules[p.character.name].randomCombat?.(p));
 const entries=plans.map(plan=>{
  const captured={events:[],rotation:null},runExecution=branching?{...execution,
   captureCombatEvent:execution.captureCombatEvent?event=>captured.events.push(event):undefined,
   captureRotation:execution.captureRotation?rotation=>{captured.rotation=rotation;}:undefined,
  }:execution;
  return {plan,captured,evaluator:createFixedTeamDpsEvaluator(api,{...input,team_dps:{...input.team_dps,widsith_themes:plan.themes}},runExecution,{profiles,rotation,effectPlan,equipmentPlan,damageModels})};
 });
 if(!branching&&entries.length===1)return entries[0].evaluator;
 const average=values=>m.div(values.reduce((a,b)=>m.add(a,b),0),values.length);
 const panel=values=>Object.fromEntries(Object.keys(values[0]).map(key=>[key,Object.fromEntries([...new Set(values.flatMap(p=>Object.keys(p[key])))].map(source=>[source,average(values.map(p=>p[key][source]||0))]))]));
 return {profiles,events:rotation.events,
  constraints:(role,builds)=>panel(entries.map(entry=>entry.evaluator.constraints(role,builds))),
  evaluate(builds,trace=false){
   const outputs=[];
   function run(entry,observed,labels,start,width){
    const {evaluator,captured}=entry,context={observed};
    if(execution.onTimelineProgress)context.onTimelineProgress=fraction=>execution.onTimelineProgress(start+width*fraction);
    captured.events=[];captured.rotation=null;
    try{
     const output=evaluator.evaluate(builds,trace,context),probability=context.probability;
     if(typeof probability!=='object'&&!probability)return;
     outputs.push({output,weight:probability,captured:{events:captured.events,rotation:captured.rotation},label:[...entry.plan.labels,...labels].join(' / ')});
    }catch(error){
     if(!(error instanceof ProcOutcomeRequired))throw error;
     // Both replays cost work irrespective of their damage probabilities.
     for(const outcome of [0,1])run(entry,new Map([...observed,[error.trialKey,outcome]]),[...labels,error.label+'：'+(outcome?'触发':'未触发')],start+outcome*width/2,width/2);
    }
   }
   entries.forEach((entry,index)=>run(entry,new Map(),[],index/entries.length,1/entries.length));
   if(branching){
    const weight=outputs.reduce((n,row)=>m.add(n,row.weight),0);
    for(const row of outputs){const outcome={label:row.label,probability:m.div(row.weight,weight)};for(const event of row.captured.events)execution.captureCombatEvent({...event,outcome});if(row.captured.rotation)execution.captureRotation({...row.captured.rotation,outcome});}
   }
   return combineTeamOutcomes(outputs,m,trace);
  },
 };
}

function createFixedTeamDpsEvaluator(api,input,execution,{profiles,rotation,effectPlan,equipmentPlan,damageModels}){
 const m=execution.math||scalarMath,numeric=createTeamNumericRules(m),sum=x=>Object.values(x||{}).reduce((a,b)=>m.add(a,b),0);
 const settings=input.team_dps,deferEndHit=rotation.followupDelay>0&&rotation.endHit==='exclude',finalizeDuration=deferEndHit||!!rotation.combatCompletions?.length,defer=finalizeDuration||equipmentPlan.some(rule=>rule&&rule.chance>0&&rule.chance<1);
 let currentRotation=rotation,equipment=createEquipmentAxisRules(profiles,rotation,settings,execution);
 const refresh=next=>{currentRotation=next;equipment=createEquipmentAxisRules(profiles,next,settings,execution);};
 const readPanel=(x,r,e)=>{
  if(execution.query)return execution.query(x,r,e,false);
  const panel=api.CommonInterface.get_attribute(prepareNativeDamageEffects(x,characterRules[x.character.name]).input);
  const converted=teamDpsBuffComposition(x,['ElementalMasteryExtra','ATKFromSecondaryConversion']);
  return {...panel,
   base_atk:{value:(panel.atk['角色基础攻击']??0)+(panel.atk['武器基础攻击']??0)},
   atk_convertible:{value:sum(panel.atk)-sum(converted.ATKFromSecondaryConversion)},
   elemental_mastery_convertible:{value:sum(panel.elemental_mastery)-sum(converted.ElementalMasteryExtra)},
  };
 };
 const readDamage=(x,r,e)=>{
  if(execution.query)return execution.query(x,r,e,true);
  const prepared=prepareNativeDamageEffects(x,characterRules[x.character.name]);x=prepared.input;
  const raw=characterRules[x.character.name].nativeAnalysis?.(api,x,e.nativeElement??null)??api.CalculatorInterface.get_damage_analysis(x,e.nativeElement??null);
  const damage=raw.stellar_detail?normalizeNativeDamage(raw,readPanel(x,r,e)):raw;
  for(const [field,entries]of Object.entries(prepared.fields)){damage[field]={...damage[field]};for(const [label,value]of entries)damage[field][label]=(damage[field][label]??0)+value;}
  const reaction=transformativeReaction(e);
  if(reaction)return {...damage,[reaction.bonus]:nativeTransformativeBonus(api,x,damage,numeric.resistance(m.sub(enemy[reaction.element.toLowerCase()+'_res'],sum(damage.res_minus))),nativeBackends[characterRules[x.character.name].nativeBackend].transformativeCoefficients[reaction.native],reaction)};
  if(isMoonCrystallize(e)){
   const panel=readPanel(x,r,e),typed=teamDpsBuffComposition(x,['CriticalGeo','CriticalDamageGeo']);
   const combine=(base,extra)=>Object.fromEntries([...new Set([...Object.keys(base),...Object.keys(extra)])].map(key=>[key,(base[key]??0)+(extra[key]??0)]));
   if(characterRules[x.character.name].nativeBackend==='extension'){
    const attributes=teamDpsBuffComposition(x,Object.values(extensionLunarAttributes));
    for(const [field,attribute] of Object.entries(extensionLunarAttributes))damage[field]=attributes[attribute];
    const em=sum(damage.em);damage.direct_mooncrystallize_compose={...damage.direct_mooncrystallize_compose,'精通':6*em/(2000+em)};
   }
   return {...damage,critical:combine(panel.critical,typed.CriticalGeo),critical_damage:combine(panel.critical_damage,typed.CriticalDamageGeo)};
  }
  if(!isStellarConduct(e)&&!isStellarSwirl(e))return damage;
  const panel=readPanel(x,r,e);
  return {...damage,critical:panel.critical,critical_damage:panel.critical_damage};
 };
 const {events,activeRole,covered}=rotation;
 const gleamBlessing=createGleamBlessing(profiles,rotation);
 const enemy=normalizeEnemy(settings.enemy);
 const characters=createCharacterRules(profiles,()=>currentRotation,m,settings);
 let effectState,effects;
  function beginEffects(builds,trace=false,read){
  const counts=builds.map(build=>{const out={};for(const item of build)out[item.set_name]=(out[item.set_name]||0)+1;return out;});
   effectState=createEffectState(effectPlan,{math:m,trace,read,rotation:()=>currentRotation,events:[],enabled:({role,definition})=>definition.equipment?m.ge(execution.setCount?execution.setCount(role,definition.equipment.set):(counts[role][definition.equipment.set]||0),definition.equipment.count):1});
  effects=createEffectResolver(effectPlan,effectState,m);
 }
 const caches=profiles.map(()=>new Map()),sourceCaches=profiles.map(()=>new Map());
 const key=b=>b.map(a=>a.id).join(',');
 const activeSetConfig=(config,build)=>execution.query?config:Object.fromEntries([...new Set(build.map(a=>a.set_name))].map(n=>{const k='config_'+n.replace(/([A-Z])/g,'_$1').slice(1).toLowerCase();return [k,config[k]];}));
  function context(role,build,e,extra=[],equipmentBuffs=[]){
  const p=structuredClone(profiles[role]),name=p.character.name,t=e.time,on=e.onField;
  characters.prepare(p,role,e);
  equipment.prepare(p,role,e,build);
  const config=characters.rules[role].skillConfig?.(e,currentRotation)||'NoConfig';
   const x={...p,artifacts:build,enemy,buffs:[...p.buffs,...characters.baseBuffs,...extra,...equipmentBuffs],skill:{index:e.index,config},team_effects:{...p.team_effects,on_field:on,recipient_on_field:on,artifact_axis:currentRotation.model==='actions'}};
  return execution.query?x:normalizeBonusInput(x);
 }
  function source(role,build,event,extra=[],equipmentBuffs=[],targetEvent,targetIds){
  const e={...event,role,onField:activeRole(event.time,event.rootOrder)===role,index:characters.rules[role].panelIndex,category:'skill'};
  const x=context(role,build,e,extra,equipmentBuffs);
  if(targetEvent)equipment.prepareTarget(x,role,targetEvent,targetIds,build);
  const k=key(build)+'/'+JSON.stringify([x.character.params,x.weapon.params,activeSetConfig(x.artifact_config,build),extra,equipmentBuffs]);
  if(!sourceCaches[role].has(k))sourceCaches[role].set(k,readPanel(x,role,e));
  return sourceCaches[role].get(k);
 }
 function equipmentState(builds,e){
  const baseBuffs=(r,at)=>[...equipment.baseBuffs(builds,r,at),...effects.resolve('base',r,at)];
  const base=profiles.map((_,r)=>baseBuffs(r,e));
   const panels=profiles.map((_,r)=>source(r,builds[r],e,[],base[r]));
   const panelsAt=at=>profiles.map((_,r)=>source(r,builds[r],at,[],baseBuffs(r,at)));
  const buffs=base.map((b,r)=>[...b,...equipment.derivedBuffs(builds,r,e,panels,panelsAt)]);
  return {panels,buffs};
 }
 function constraintPanel(role,builds){
   const e={time:0,rootOrder:-1,order:-1},s=equipmentState(builds,e),p=source(role,builds[role],e,[],s.buffs[role]);
  return {...p,recharge:{...p.recharge,...equipment.convertedRecharge(role,s.panels)}};
 }
 // Constraint panels are read before the first command; no future lifecycle
 // needs replaying merely to read that pre-combat state.
  function constraints(role,builds){beginEffects(builds);refresh(rotation);return constraintPanel(role,builds);}
 const attackBuffs=(role,e,panels)=>{
  const bonus=currentRotation.reactionAt?.(e).elementBonus??0;
  return [...characters.attackBuffs(role,e,panels),...effects.resolve('attack',role,e,(source,dependency)=>sum(panels[source][dependency.stat])),
   ...(typeof bonus==='object'||bonus?[effect('极星辉域',{BonusCryo:bonus,BonusElectro:bonus})]:[])];
 };
 function evaluate(builds,trace=false,procContext={}){
   const onTimelineProgress=procContext.onTimelineProgress??execution.onTimelineProgress;
   const outcomePrefix=JSON.stringify([settings.widsith_themes,[...(procContext.observed??[])]]);
   const choices=createOutcomeChoices(m,procContext.observed,execution.random?(id,p)=>execution.random(outcomePrefix+'/'+id,p):undefined);
   const outcomes=createHitOutcomes(m,choices.draw,role=>rotation.slots[role]);
  const combat=rotation.runtimeRoles?createCharacterCombat(profiles,rotation,{math:m,observeHit:observeProcHit,refresh,settings,random:choices.draw,readStat:(role,stat,event)=>sum(panelAt(role,event)[stat])}):null;
  const candidateRotation=combat?.rotation??rotation;
  // A marginal Royal distribution is sufficient for damage-only averaging.
  // Once its CR feeds nonlinear random healing, retain the actual hit result
  // and candidate-owned stacks through the same outcome mechanism.
  const royalWeapons=profiles.map(p=>['RoyalLongsword','RoyalSpear','RoyalGrimoire'].includes(p.weapon.name));
  const exactRoyal=profiles.map((p,r)=>royalWeapons[r]&&!!characters.rules[r].randomHealth?.(p)),royalStacks=profiles.map(()=>0);
  
  beginEffects(builds,trace,readEffectStat);
  refresh({...candidateRotation,heals:[],bonds:[]});
  const results=createHitResults(m,profiles.length,{defer}),{rows,totals,byRole}=results;
  const capturedEvents=defer&&execution.captureCombatEvent?[]:undefined;
  const panelAt=(r,h)=>{
   const s=equipmentState(builds,h),panel=source(r,builds[r],h,attackBuffs(r,h,s.panels),s.buffs[r]);
   if(!exactRoyal[r])return panel;
   const critical={...panel.critical};delete critical['宗室被动等效'];
   critical['宗室·当前叠层']=m.mul(royalStacks[r],.06+.02*profiles[r].weapon.refine);
   return {...panel,critical};
  };
  function readEffectStat(role,dependency,event){
   const s=equipmentState(builds,event);
   const panel=dependency.stage==='base'?s.panels[role]:source(role,builds[role],event,attackBuffs(role,event,s.panels),s.buffs[role]);
   return sum(panel[dependency.stat]);
  }
  const healAt=h=>{
   const at=snapshotEvent(h),s=equipmentState(builds,at),live=h.statSnapshot?equipmentState(builds,h):s,r=h.role,extra=attackBuffs(r,at,s.panels);
   const panel=source(r,builds[r],at,extra,s.buffs[r]);
   const native=index=>{
    const x=context(r,builds[r],{...at,index,onField:activeRole(at.time,at.rootOrder)===r},extra,s.buffs[r]);
    const d=readDamage(x,r,{...at,index});
    return {amount:m.add(m.add(m.add(m.add(m.mul(sum(d.atk),sum(d.atk_ratio)),m.mul(sum(d.hp),sum(d.hp_ratio))),m.mul(sum(d.def),sum(d.def_ratio))),m.mul(sum(d.em),sum(d.em_ratio))),sum(d.extra_damage)),outgoing:sum(d.healing_bonus)};
   };
   const {amount,outgoing}=equipmentHealingBase(h,panel,profiles[r],m)??characters.instances[r].healingBase(h,panel,native);
   return h.recipients.map(j=>{
     const recipient=source(j,builds[j],h,[],live.buffs[j]),x=context(j,builds[j],h,[],live.buffs[j]);
    let value=equipmentRecipientHealing(h,amount,recipient,profiles[r],m);
    value=characters.instances[r].recipientHealing?.(h,j,value,recipient)??value;
    const incoming=m.add(characters.incoming(h,j),sum(teamDpsBuffComposition(x,['IncomingHealingBonus'],m).IncomingHealingBonus));
    return numeric.healAmount(value,outgoing,incoming);
   });
  };
  const counts=builds.map(b=>{const out={};for(const a of b)out[a.set_name]=(out[a.set_name]||0)+1;return out;});
  const has=(r,name)=>m.ge(execution.setCount?execution.setCount(r,name):(counts[r][name]||0),4);
   const runtimeEquipment=createRuntimeEquipmentEvents(profiles,candidateRotation,m,settings,{...procContext,rules:equipmentPlan,echoesEnabled:r=>has(r,'EchoesOfAnOffering')});
   procContext.clocks=runtimeEquipment.clocks;
  const healingDamage=createEquipmentHealingDamage(profiles,rotation,h=>sum(h.rawAmounts),has,settings,m);
  const royal=profiles.map(()=>[1,0,0,0,0,0]);
  // Models share native inputs, effect reads, snapshots and source provenance.
  // This service is read-only: selecting another target cannot spend a use.
  function nativeDamageAt(e,targetIds){
   const r=e.role,element=characters.hitElement(r,e);
   const state=equipmentState(builds,e),at=snapshotEvent(e),statState=e.statSnapshot?equipmentState(builds,at):state,values=attackBuffs(r,at,statState.panels),attackCount=values.length;
   const sourceAt=role=>source(role,builds[role],e,attackBuffs(role,e,state.panels),state.buffs[role]);
   if(isMoonCrystallize(e))values.push(...gleamBlessing(e,at=>equipmentState(builds,at).panels,m));
   values.push(...characters.damageBuffs(r,{...e,element,targetIds},state.panels,sourceAt));
   values.push(...equipment.targetBuffs(builds[r],r,e,targetIds,builds));
   if(element==='Physical'&&currentRotation.reactionAt){
    const targetState=currentRotation.reactionAt(e),minus=targetIds.length?m.div(targetIds.reduce((n,id)=>m.add(n,targetState.targets[id].physicalResMinus),0),targetIds.length):0;
    if(typeof minus==='object'||minus)values.push(effect('超导／极星辉域',{ResMinusPhysical:minus}));
   }
     values.push(...effects.resolve('damage',r,{...e,element},(role,dependency,readEvent)=>readEvent===e.effectEvent?readEffectStat(role,dependency,readEvent):sum((dependency.stage==='base'?state.panels[role]:sourceAt(role))[dependency.stat]),targetIds));
    if(healingDamage.flat.has(eventKey(e)))values.push(effect('昔时之歌·昔时的回响',{ExtraDmgBase:healingDamage.flatFor(e,targetIds)}));
   const health=currentRotation.healthAt(e);
   const x=context(r,builds[r],{...at,targetIds},values,statState.buffs[r]);equipment.prepareTarget(x,r,e,targetIds,builds[r]);
   const cacheKey=key(builds[r])+'/'+JSON.stringify([x.character,x.weapon.params,activeSetConfig(x.artifact_config,builds[r]),values,statState.buffs[r],e.index,e.category,e.nativeElement,e.damageModel,e.furinaC6,x.skill.config]);
   let d=caches[r].get(cacheKey);
   if(!d){d=readDamage(x,r,e);caches[r].set(cacheKey,d);}
   let liveInput;
   if(e.statSnapshot){
    // A skill snapshots its caster's stats; target resistance/defense and
    // character damage modifiers still use the actual impact's state.
    const liveValues=e.statSnapshot.fields===undefined?values:[...attackBuffs(r,e,state.panels),...values.slice(attackCount)];
    liveInput=context(r,builds[r],{...e,targetIds},liveValues,state.buffs[r]);
    equipment.prepareTarget(liveInput,r,e,targetIds,builds[r]);
    const target=readDamage(liveInput,r,e);
    d=mergeSnapshotDamage(d,target,e.statSnapshot.fields);
   }
   return {damage:d,element,health,describe:value=>execution.query?describeCompiledTeamSources(value):e.statSnapshot?.fields===undefined?describeTeamBuffSources(x,value):mergeSnapshotDamage(describeTeamBuffSources(x,value),describeTeamBuffSources(liveInput,value),e.statSnapshot.fields)};
  }
  function createCriticalResolver(e){
   const r=e.role,royalBefore=royal[r];
   return (damage,collect,extra=0)=>{
    let d=damage;
    if(royalWeapons[r]){
     d={...d,critical:{...d.critical}};delete d.critical['宗室被动等效'];
     if(exactRoyal[r])d.critical['宗室·当前叠层']=m.mul(royalStacks[r],.06+.02*profiles[r].weapon.refine);
     else{
      const baseCritical=m.add(sum(d.critical),extra),step=royalHit(royalBefore,baseCritical,profiles[r].weapon.refine,m);
      if(collect)royal[r]=step.state.map((value,i)=>m.choose(e.enabled??1,value,royalBefore[i]));
      d.critical['宗室·逐击概率']=m.sub(step.critical,m.min(1,m.max(0,baseCritical)));
     }
    }
    if(equipmentWeakpoint(profiles[r],e))d={...d,critical:{...d.critical,'命中弱点':m.sub(1,m.min(1,m.max(0,m.add(sum(d.critical),extra))))}};
    return {damage:d,critical:m.min(1,m.max(0,m.add(sum(d.critical),extra)))};
   };
  }
  function scoreSkill(e){
    let row;
    const criticalFor=createCriticalResolver(e);
    // Scoring selection only reads the actual contact's state.
    function resolveDamage(targetIds,collect,diagnose=collect){
   const r=e.role,targets=targetIds.length,{damage:native,element,health,describe}=nativeDamageAt(e,targetIds);
   let d=native;
    const multiplier=characters.instances[r].multiplier?.(e)??1;
   const talentPart=value=>scaleTalentPart(m,e,value);
   const talentFields=new Set(['技能倍率',...(e.talentRatioFields||[])]),talent=Object.entries(d.atk_ratio).filter(([name])=>talentFields.has(name)).reduce((n,[,v])=>m.add(n,v),0);
   let atkRatio=talentPart(sum(d.atk_ratio)),additive=0;
   if(characters.rules[r].separateAtkRatio||e.ratio!==undefined){
    // Published damage analysis separates the talent ratio from per-hit ATK additions.
    atkRatio=m.mul(e.ratio===undefined?talentPart(talent):e.ratio,multiplier);
    additive=m.mul(sum(d.atk),m.sub(sum(d.atk_ratio),talent));
   }
   const echoGate=has(r,'EchoesOfAnOffering'),echoesProbability=runtimeEquipment.echoes.has(eventKey(e))&&(typeof echoGate==='object'||echoGate)?m.choose(echoGate,runtimeEquipment.echoes.get(eventKey(e)),0):undefined,echoesRatio=m.mul(.7,echoesProbability??0);
   const hpExtra=m.add(e.hpRatioBonus??0,m.mul(d.hp_ratio['技能倍率']??0,m.sub(characters.instances[r].hpRatioMultiplier?.(e)??1,1))),hpRatio=m.add(sum(d.hp_ratio),hpExtra);
   const scaled=m.add(m.add(m.add(m.mul(sum(d.atk),atkRatio),talentPart(m.mul(sum(d.hp),hpRatio))),talentPart(m.mul(sum(d.def),sum(d.def_ratio)))),talentPart(m.mul(sum(d.em),sum(d.em_ratio))));
   const base=m.add(m.add(m.add(m.mul(scaled,m.add(1,sum(d.independent_damage_multiplier))),additive),m.mul(sum(d.atk),echoesRatio)),sum(d.extra_damage));
   const level=profiles[r].character.level,def=numeric.defense(level,enemy.level,sum(d.def_minus),sum(d.def_penetration));
   const res0=m.sub(enemy[element.toLowerCase()+'_res'],sum(d.res_minus)),res=numeric.resistance(res0);
   const resolvedCritical=criticalFor(d,collect);d=resolvedCritical.damage;
   const cd=sum(d.critical_damage),cr=resolvedCritical.critical;
   const damage=numeric.damage(base,sum(d.bonus),def,res,m.mul(targets,e.enabled??1),cr,cd);
    if(trace&&diagnose){
     const detail=describe(d);
    // Describe the scored hit, not the unsplit native skill or hypothetical reactions.
    const split=values=>Object.fromEntries(Object.entries(values).map(([name,value])=>[name,talentPart(value)]));
    const adjusted=characters.rules[r].separateAtkRatio||e.ratio!==undefined;
    const analysis={team_hit:true,target_count:targets,element,is_heal:false,is_shield:false,normal:{...damage},
     ...Object.fromEntries(['atk','hp','def','em','extra_damage','independent_damage_multiplier','critical','critical_damage','bonus','def_minus','def_penetration','res_minus'].map(k=>[k,{...detail[k]}])),
     atk_ratio:adjusted?{'技能倍率':m.div(atkRatio,multiplier),...(multiplier===1?{}:{[characters.rules[r].ratioLabel]:m.mul(m.div(atkRatio,multiplier),m.sub(multiplier,1))})}:split(detail.atk_ratio),
     atk_additive_ratio:{...(adjusted?Object.fromEntries(Object.entries(detail.atk_ratio).filter(([name])=>!talentFields.has(name))):{}),...(echoesProbability===undefined?{}:{[execution.query?'来歆余响4':`来歆余响4（70% × ${Number((echoesProbability*100).toFixed(2))}%）`]:echoesRatio})},
     hp_ratio:split({...detail.hp_ratio,...(hpExtra===0?{}:{[characters.rules[r].hpRatioLabel]:hpExtra})}),def_ratio:split(detail.def_ratio),em_ratio:split(detail.em_ratio)};
    row={...e,...damage,analysis,fanfare:health.fanfare,furina_overflow:health.overflow,hp_ratios:health.ratios,echoes_probability:echoesProbability,atk:sum(d.atk),hp:sum(d.hp),em:sum(d.em),crit:cr,crit_damage:cd,bonus:sum(d.bonus),flat:sum(d.extra_damage),def,res};
   }
    return {damage,critical:cr,row:trace&&diagnose?row:undefined};
    }
    return resolveContacts(e,resolveDamage);
  }
  // All crit-capable native models share contact identity and actual/scored
  // target selection. A crit-triggered heal reads this contact, never resamples.
  function resolveContacts(e,compute,{critical=true}={}){
    const actualTargets=hitTargets(e,settings),selectedTargets=scoredTargets(e,settings),trackRoyal=critical&&exactRoyal[e.role],trackCritical=critical&&(trackRoyal||equipmentObservesCritical(profiles[e.role],e));let row;
    function resolveDamage(ids,collect,observe=false,diagnose=collect){
     const result=compute(ids,collect,diagnose);if(result.row)row=result.row;
     return observe?outcomes.contact(e,ids[0],result.critical,result.damage):result.damage;
    }
    if(effects.needsIndividualTargets(e.role,{...e,element:characters.hitElement(e.role,e)})||equipment.needsIndividualTargets(e.role,builds[e.role])||characters.needsIndividualTargets(e)||candidateRotation.elementalTargets&&characters.hitElement(e.role,e)==='Physical'){
     const zero=()=>({expectation:0,critical:0,non_critical:0}),selected=zero(),actual=zero(),details=[];
     const observe=trackCritical;
     if(observe)outcomes.begin(e);
     for(const [i,target]of actualTargets.entries()){
      const chosen=selectedTargets.includes(target),value=resolveDamage([target],i===0,observe,chosen),damage=observe?{expectation:value.damage,critical:value.critical_damage,non_critical:value.non_critical}:value;
      if(trackRoyal)royalStacks[e.role]=m.choose(e.enabled??1,m.choose(value.critical,0,m.min(5,m.add(royalStacks[e.role],1))),royalStacks[e.role]);
      for(const key of Object.keys(actual)){actual[key]=m.add(actual[key],damage[key]);if(chosen)selected[key]=m.add(selected[key],damage[key]);}
      if(trace&&chosen){Object.assign(row,damage);Object.assign(row.analysis.normal,damage);if(observe)row.contacts=[value];details.push(targetObservation(row,e,target,rotation.slots[e.role]));}
     }
     return {selected,actual,row:trace?details:undefined};
    }
    let selected=resolveDamage(selectedTargets,true),actual=actualTargets.length===selectedTargets.length?selected:resolveDamage(actualTargets,false);
    if(trackCritical){
     outcomes.begin(e);
     const contacts=actualTargets.map(target=>{
      const contact=resolveDamage([target],false,true);
      if(trackRoyal)royalStacks[e.role]=m.choose(e.enabled??1,m.choose(contact.critical,0,m.min(5,m.add(royalStacks[e.role],1))),royalStacks[e.role]);
      return contact;
     });
     const total=filter=>contacts.filter(filter).reduce((value,contact)=>m.add(value,contact.damage),0);
     selected={...selected,expectation:total(contact=>selectedTargets.includes(contact.targetId))};actual={...actual,expectation:total(()=>true)};
     if(row){row.expectation=selected.expectation;row.analysis.normal.expectation=selected.expectation;row.contacts=contacts;}
    }
    return {selected,actual,row};
  }
  function scoreEquipment(e){
   return resolveContacts({...e,element:'Physical'},(ids,_collect,diagnose)=>{
    const r=e.role,at=e.snapshot||e,s=equipmentState(builds,at),extra=attackBuffs(r,at,s.panels),targetEvent={...e,element:'Physical',targetIds:ids,onField:activeRole(e.time,e.rootOrder)===r};
    const sourceAt=role=>source(role,builds[role],at,attackBuffs(role,at,s.panels),s.buffs[role]);
    if(!e.noCrit)extra.push(...characters.damageBuffs(r,targetEvent,s.panels,sourceAt));
    if(!e.noCrit)extra.push(...equipment.targetBuffs(builds[r],r,e,ids,builds));
    const p=source(r,builds[r],at,extra,s.buffs[r],targetEvent,ids);
    const ratio=e.cryoRatio===undefined?e.ratio:m.choose(currentRotation.model==='actions'?currentRotation.reactionAt(e).targets[ids[0]].cryoAffected:equipment.element.includes('Cryo'),e.cryoRatio,e.ratio);
    const base=e.fixed??m.mul(sum(p[e.stat]),ratio),bonus=e.fixed===undefined?sum(p.bonus_physical):0;
    const targetState=equipmentState(builds,e),targetInput=context(r,builds[r],e,[],targetState.buffs[r]);
    if(currentRotation.reactionAt&&ids.length)targetInput.buffs.push(effect('超导／极星辉域',{ResMinusPhysical:currentRotation.reactionAt(e).targets[ids[0]].physicalResMinus}));
    const reduction=teamDpsBuffComposition(targetInput,['DefMinus','DefPenetration','ResMinusBase','ResMinusPhysical'],m);
    const level=profiles[r].character.level,def=e.ignoreDefense?1:numeric.defense(level,enemy.level,sum(reduction.DefMinus),sum(reduction.DefPenetration));
    const res0=m.sub(m.sub(enemy.physical_res,sum(reduction.ResMinusBase)),sum(reduction.ResMinusPhysical)),res=numeric.resistance(res0);
    const cr=e.noCrit?0:e.forceCritical?1:m.min(1,m.max(0,sum(p.critical))),cd=e.noCrit?0:sum(p.critical_damage),probability=e.enabled??1,targetCount=ids.length,n=m.mul(m.mul(m.mul(m.mul(m.mul(base,m.add(1,bonus)),def),res),probability),targetCount);
    const damage={non_critical:n,critical:m.mul(n,m.add(1,cd)),expectation:m.mul(n,m.add(1,m.mul(cr,cd)))};let row;
    if(trace&&diagnose&&targetCount){
     const input=context(r,builds[r],at,extra,s.buffs[r]);equipment.prepareTarget(input,r,e,ids,builds[r]);
     const detail=execution.query?describeCompiledTeamSources(p):describeTeamBuffSources(input,p);
     const analysis={team_hit:true,event_probability:probability,target_count:targetCount,ignore_defense:!!e.ignoreDefense,element:'Physical',normal:{...damage},is_heal:false,is_shield:false,
      atk:{...detail.atk},hp:{...detail.hp},def:{...detail.def},em:{...detail.elemental_mastery},atk_ratio:e.stat==='atk'?{[e.label]:ratio}:{},hp_ratio:e.stat==='hp'?{[e.label]:ratio}:{},def_ratio:{},em_ratio:{},atk_additive_ratio:{},independent_damage_multiplier:{},
      extra_damage:e.fixed===undefined?{}:{[e.label]:e.fixed},bonus:e.fixed===undefined?{...detail.bonus_physical}:{},critical:e.noCrit||e.forceCritical?{'追加攻击暴击规则':cr}:{...detail.critical},critical_damage:e.noCrit?{'追加攻击暴击规则':0}:{...detail.critical_damage},def_minus:reduction.DefMinus,def_penetration:reduction.DefPenetration,res_minus:Object.fromEntries([...new Set([...Object.keys(reduction.ResMinusBase),...Object.keys(reduction.ResMinusPhysical)])].map(k=>[k,m.add(reduction.ResMinusBase[k]||0,reduction.ResMinusPhysical[k]||0)]))};
     row={...e,...damage,analysis,category:'equipment',part:0,onField:targetEvent.onField,atk:sum(p.atk),hp:sum(p.hp),crit:cr,crit_damage:cd,bonus,flat:e.fixed||0,def,res};
    }
    return {damage,critical:cr,row};
   },{critical:!e.noCrit});
  }
  const scoreHit=damageModels({nativeSkill:scoreSkill,equipmentPhysical:scoreEquipment,results,
   math:m,numeric,profiles,settings,enemy,trace,panelAt,outcomes,actorIds:rotation.slots,
   nativeDamageAt,createCriticalResolver,resolveContacts,
   reactionLevelBase:role=>reactionLevelBase(api,profiles[role].character.level),
   // Use the package's infusion-capable native formula only as a stat probe;
   // fixed-element burst formulae can ignore the requested reaction element.
   nativeReactionAt:(e,ids)=>{
    const event={...e,index:characters.rules[e.role].reactionStatIndex,nativeElement:e.element,statSnapshot:undefined},live=nativeDamageAt(event,ids);
    if(!e.reactionSnapshot)return live;
    // Reaction source capture includes damage-stage reaction enhancements.
    // A skill snapshot deliberately keeps those live, so read this historical
    // reaction position independently and merge only its declared source fields.
    const fields=e.reactionSnapshot.fields??['em',transformativeReaction(e).bonus];
    const at=snapshotEvent({...event,statSnapshot:{...e.reactionSnapshot,fields}}),captured=nativeDamageAt({...at,statSnapshot:undefined},ids);
    return {...live,damage:mergeSnapshotDamage(captured.damage,live.damage,fields),describe:()=>mergeSnapshotDamage(captured.describe(captured.damage),live.describe(live.damage),fields)};
   },
   targets:e=>({actual:hitTargets(e,settings),scored:scoredTargets(e,settings)}),
   effects:(stage,role,event,targetIds)=>effects.resolve(stage,role,event,readEffectStat,targetIds),
   needsIndividualTargets:(role,event)=>effects.needsIndividualTargets(role,event),
  });
  const healthState=createPortableHealth(profiles,builds,candidateRotation,{panelAt,healAt,criticalHitAt:outcomes.anyCritical,refresh,...execution,settings,random:choices.draw});
  combat?.bind(healthState.rotation);
  const resolved=resolveCombatTimeline(effectPlan.schedule,healthState,effectState,{
   ...(combat?{math:m,horizon:rotation.simulationHorizon??rotation.duration,minimumDuration:rotation.combatDurationFloor,prepareEvent:combat.prepare,followup:combat.followup,deferEndHit,finalizeDuration}:{}),
   beforeHit(event){runtimeEquipment.beforeHit(event);healingDamage.beforeHit(event);},
   hit:scoreHit,
    afterEvent(event,enqueue){
     healingDamage.afterEvent(event,enqueue);combat?.after(event,enqueue);runtimeEquipment?.afterEvent(event,enqueue);
     if(capturedEvents)capturedEvents.push(event);else execution.captureCombatEvent?.(event);
     if(onTimelineProgress&&rotation.duration>0&&typeof event.time==='number')
      onTimelineProgress(Math.min(1,Math.max(0,event.time/rotation.duration)));
    },
  });
  const conditioned=procContext.observed?.size?conditionProcClocks(runtimeEquipment.clocks,procContext.observed,m):{probability:1};
  const visible=event=>finalizeDuration?visibleAtEnd(m,event,resolved.duration,rotation.endHit==='include'||['cast','switch','action','resource'].includes(event.kind)):1;
  procContext.probability=m.mul(conditioned.probability,choices.weight);results.finish(conditioned.marginals,visible);
  if(finalizeDuration&&trace)effectState.changes.splice(0,effectState.changes.length,...effectState.changes.flatMap(row=>{const gate=visible(row);return typeof gate==='object'?[{...row,enabled:m.choose(gate,row.enabled??1,0)}]:gate?[row]:[];}));
  if(capturedEvents)for(const event of capturedEvents){const reported=results.report(event);if(reported)execution.captureCombatEvent(reported);}
  refresh(resolved);execution.captureRotation?.(resolved);
  rows.sort(compareEvents);
  return {...totals,total_damage:totals.expectation,dps:m.div(totals.expectation,resolved.duration),duration:resolved.duration,character_damage:byRole,profiles,panels:builds.map((b,r)=>constraintPanel(r,builds)),...(trace?{hits:rows,heals:resolved.heals,bonds:resolved.bonds,health:resolved.health,resources:resolved.resources,effects:effectState.changes,enemy}:{}),fanfare:resolved.health.reduce((v,h)=>m.max(v,m.choose(h.enabled??1,h.fanfare,0)),0),furina_overflow:resolved.health.reduce((v,h)=>m.max(v,m.choose(h.enabled??1,h.overflow,0)),0)};
 }
 return {evaluate,constraints,profiles,events};
}
