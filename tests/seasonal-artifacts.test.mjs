import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {ref} from 'vue';
import {singleCalculatorInputs} from './helpers/single-calculator-inputs.mjs';
import {rosterAttributes,rosterBaseValue} from '../src/algorithms/roster-attributes.mjs';
import {fixture,optimizer} from '../beta-tools/interface-audit-7108.mjs';
import {createActionAxis} from '../beta-data/team-engine/action-config.mjs';
import {epochalAdventStars} from '../beta-data/equipment-combat-facts.mjs';
import {createTeamDpsEvaluator} from '../beta-data/team-dps-evaluator.mjs';
import {scalarMath} from '../beta-data/team-dps-numeric-rules.mjs';
import {normalizeEnemy} from '../beta-data/enemy-interface.mjs';
import {compileTeamDpsExpression} from '../beta-data/team-dps-program.mjs';
import {createTeamDpsComputation} from '../beta-data/team-dps-computation.mjs';
import {capturedTeamGraph} from '../beta-data/team-dps-graph-reader.mjs';
import {compareEventValues,nativeEventTrace} from './helpers/team-dps-result-comparison.mjs';

const {api}=await import('../beta-tools/runtime-team-dps-graph.mjs');
const epochal='EpochalAdvent',empyrean='EmpyreanSojourn',radiance='肇史之遗4·不灭明光';
const near=(a,b)=>assert.ok(Math.abs(a-b)<1e-9*Math.max(1,Math.abs(b)),String(a)+' != '+b);
const sum=x=>Object.values(x).reduce((a,b)=>a+b,0);
const gear=(name,count=4,offset=0)=>fixture().artifacts.map((a,i)=>({...a,id:offset+i+1,set_name:i<count?name:'Empty'}));

test('新套装的两件、四件和冰元素暴击率各按所属乘区结算',()=>{
 const x=fixture('Kaeya'),stats=artifacts=>api.CommonInterface.get_attribute({...x,artifacts});
 const empty=stats(gear('Empty')),two=stats(gear(epochal,2));
 near(sum(two.atk)-sum(empty.atk),.18*(empty.atk['武器基础攻击']+empty.atk['角色基础攻击']));
 near(sum(stats(gear(empyrean,2)).recharge)-sum(empty.recharge),.2);
 function hit(name,index,count=4){
  return api.CalculatorInterface.get_damage_analysis({...x,artifacts:gear(name,count),skill:{...x.skill,index},
   artifact_config:{config_epochal_advent:{rate:.5}}},null);
 }
 near(hit(epochal,10).critical[radiance],.1);
 assert.equal(hit(epochal,0).critical[radiance],undefined);
 for(const index of [10,11])near(hit(empyrean,index).bonus['遥天奉翠华引4'],.25);
 assert.equal(hit(empyrean,0).bonus['遥天奉翠华引4'],undefined);
 assert.equal(hit(empyrean,10,2).bonus['遥天奉翠华引4'],undefined);

 const ana=fixture('Anastasya');
 Object.assign(ana.character.params.Anastasya,{protection:2,radiance:1});
 const result=api.CalculatorInterface.get_damage_analysis({...ana,artifacts:gear(epochal),skill:{...ana.skill,index:27},
  artifact_config:{config_epochal_advent:{rate:.5}}},null);
 near(result.stellar_detail.critical[radiance],.1);
 near(result.stellar_detail.reaction_critical[radiance],.1);
});

test('固定元素的星超导不随普通攻击附魔改变肇史之遗暴击率',()=>{
 for(const [name,index,skill,params,infusion,bonus] of [
  ['Anastasya',27,'GloryBurst',{protection:2,radiance:1},'Pyro',.2],
  ['Danica',10,'Guard',{form:1,radiance:true},'Cryo',undefined],
 ]){
  const x=fixture(name);
  Object.assign(x.character.params[name],params);
  const source='dmg hit = '+name+'.'+skill+'\nresult = hit.direct_stellarconduct.e';
  Object.assign(x.target_function,{use_dsl:true,dsl_source:source});
  x.artifacts=gear(epochal,5);
  x.artifact_config={config_epochal_advent:{rate:1}};
  x.skill.index=index;
  const dsl=api.DSLInterface.run(source+'\nprint(result)',optimizer(x),x.artifacts);
  assert.equal(dsl.is_error,false,dsl.error_msg);
  const optimized=api.OptimizeSingleWasm.optimize(optimizer(x),x.artifacts);
  for(const element of [null,infusion]){
   const hit=api.CalculatorInterface.get_damage_analysis(x,element);
   assert.equal(hit.stellar_detail.critical[radiance],bonus);
   assert.equal(hit.stellar_detail.reaction_critical[radiance],bonus);
   near(Number(dsl.output.trim().split(/\s+/).at(-1)),hit.direct_stellarconduct.expectation);
   near(optimized[0].value,hit.direct_stellarconduct.expectation);
  }
 }
});

test('主词条筛选后实际参选的装备才满足新套装约束',()=>{
 const p=fixture('Anastasya');
 const pool=[...gear(empyrean).slice(0,4),gear('GladiatorsFinale',5)[4]];
 const find=(extra=[])=>api.OptimizeSingleWasm.optimize({...optimizer(p),constraint:{set_mode:{Set4:empyrean}},
  filter:{goblet_main_stat:['CryoBonus']}},[...pool,...extra]);
 const cup={...pool[3],id:6,main_stat:['CryoBonus',.466]};
 assert.deepEqual(find(),[]);
 assert.deepEqual(find([{...cup,set_name:'GladiatorsFinale'}]),[]);
 assert.deepEqual(find([cup]).map(row=>row.goblet),[cup.id]);
});

test('女皇在计算器自动使用满星火覆盖率，自定义时使用手填值',()=>{
 const ana=fixture('Anastasya');
 Object.assign(ana.character.params.Anastasya,{protection:2,radiance:1});
 ana.skill.index=27;
 const manual=ref({config_epochal_advent:{rate:.25}}),mode=ref('auto');
 const inputs=singleCalculatorInputs(ana,gear(epochal),manual,mode);
 function check(rate){
  const preview=inputs.preview.value;
  assert.equal(preview.artifact_config.config_epochal_advent.rate,rate);
  assert.equal(inputs.optimize().artifact_config.config_epochal_advent.rate,rate);
  assert.equal(inputs.panel().artifact_config.config_epochal_advent.rate,rate);
  const hit=api.CalculatorInterface.get_damage_analysis(preview,null).stellar_detail;
  near(hit.critical[radiance],.2*rate);
  near(hit.reaction_critical[radiance],.2*rate);
 }
 check(1);
 mode.value='custom';
 check(.25);
});

test('库存配装按候选实得的四件和混搭计分，返回原圣遗物编号',()=>{
 const p=fixture('Kaeya');
 Object.assign(p.target_function,{use_dsl:true,dsl_source:'dmg hit = Kaeya.E1\nresult = hit.normal.e'});
 const e=gear(empyrean,5,0),o=gear('GladiatorsFinale',5,100);
 const find=mode=>api.OptimizeSingleWasm.optimize({...optimizer(p),constraint:{set_mode:mode}},[...e,...o]);
 const score=build=>api.CalculatorInterface.get_damage_analysis({...p,artifacts:build,skill:{...p.skill,index:10}},null).normal.expectation;
 const byId=new Map([...e,...o].map(a=>[a.id,a]));
 const run=api.DSLInterface.run(p.target_function.dsl_source+'\nprint(result)',optimizer(p),e);
 assert.equal(run.is_error,false,run.error_msg);
 near(Number(run.output.trim().split(/\s+/).at(-1)),score(e));
 const fields=['flower','feather','sand','goblet','head'];
 for(const [mode,required] of [[{Set4:empyrean},4],[{Set22:[empyrean,'GladiatorsFinale']},2],['Any',0]]){
  const rows=find(mode);
  assert.ok(rows.length);
  for(const row of rows){
   const build=fields.map(key=>byId.get(row[key]));
   assert.equal(build.length,5);
   assert.ok(build.filter(a=>a.set_name===empyrean).length>=required);
   near(row.ratio,row.value/rows[0].value);
   near(row.value,score(build));
  }
 }
 assert.deepEqual(find({Set4:epochal}),[]);
});

test('女皇可应用两套新圣遗物混搭的配装结果并显示常驻属性',()=>{
 const input=fixture('Anastasya','MaxATK');
 const panel=artifacts=>rosterAttributes({...input,artifacts});
 const bare=panel([]);
 const reference=panel([input.artifacts[0]]);
 for(const set_name of [epochal,empyrean]){
  assert.deepEqual(panel([{...input.artifacts[0],set_name}]),reference);
 }
 const items=input.artifacts.map((a,i)=>({...a,set_name:i<2?epochal:i<4?empyrean:a.set_name}));
 const [result]=api.OptimizeSingleWasm.optimize({
  ...optimizer(input),constraint:{set_mode:{Set22:[epochal,empyrean]}},
 },items);
 assert.ok(result);
 const equipped=['flower','feather','sand','goblet','head'].map(slot=>items.find(item=>item.id===result[slot]));
 const stats=panel(equipped);
 near(stats.atk['肇史之遗2'],.18*rosterBaseValue('atk',bare.atk));
 near(stats.recharge['遥天奉翠华引2'],.2);
 assert.equal(sum(stats.critical),sum(bare.critical));
});

test('星火上限两枚，站场每三秒扣一枚，退场期间保留',()=>{
 const roots=[
  {kind:'cast',action:'skill',role:0,time:0,rootOrder:0},
  {kind:'action',actionId:'normal.1',role:0,time:.5,rootOrder:100},
  {kind:'cast',action:'burst',role:0,time:1,rootOrder:200},
  {kind:'switch',role:1,time:4,rootOrder:300},
  {kind:'switch',role:0,time:10,rootOrder:400},
 ];
 const sample=t=>epochalAdventStars({activeRole:()=>0},roots,0,{time:t,rootOrder:Infinity},scalarMath,()=>1);
 assert.deepEqual([0,1,3,7,10,12.99,13].map(sample),[1,2,1,1,1,1,0]);
});

test('四人轴以命中类型计算星火暴击，编译结果与逐击结算一致',async()=>{
 const names=['Anastasya','Danica','Odette','Alyosha'],axis=createActionAxis('seasonal-artifacts',names);
 axis.timeline=[
  ['mark','member4','skill',0],['glory','member1','skill.hold',1000],
  ['normal','member1','normal.1',1300],['anchor','member2','skill',4300]
 ].map(([id,actor,action,timeMs])=>({id,actor,action,timeMs,kind:'action'}));
 axis.timeline.push({id:'end',kind:'switch',actor:'member2',timeMs:9000});
 const builds=[gear(epochal,4),gear(empyrean,4,100),gear('Empty',0,200),gear('Empty',0,300)];
 const single_interfaces=names.map((name,i)=>({...fixture(name),artifacts:builds[i]}));
 const input={single_interfaces,team_dps:{axis,enemy:normalizeEnemy({level:100}),enemy_count:1,damage_scope:'all'}};
 const reference=createTeamDpsEvaluator(api,input).evaluate(builds,true);
 const e=reference.hits.find(h=>h.role===0&&h.label==='极星圣裁');
 const star=reference.hits.find(h=>h.role===0&&h.damageModel==='direct.stellarConduct');
 near(e.analysis.critical[radiance],.2);
 near(star.analysis.critical_stellarconduct[radiance],.4);
 near(reference.panels[1].recharge['遥天奉翠华引2'],.2);
 near(reference.hits.find(h=>h.role===1&&h.label==='涤尘准锚').analysis.bonus['遥天奉翠华引4'],.25);

 const read=name=>JSON.parse(readFileSync(new URL('../beta-data/team-dps-native/'+name+'.json',import.meta.url)));
 const resources={capture:capturedTeamGraph,libraries:[read('native-functions'),read('extension-functions')],extensionSlots:read('extension-slots')};
 const artifacts=builds.flat(),model=compileTeamDpsExpression(api,input,artifacts,resources,undefined,{trace:true});
 const computation=createTeamDpsComputation(model,artifacts);
 try{
  const {results:[computed]}=await computation.score([builds.map(build=>build.map(a=>a.id))],{detail:true});
  near(computed.expectation,reference.expectation);
  compareEventValues(computed.eventTrace,nativeEventTrace(reference));
 }finally{computation.dispose();}
});
