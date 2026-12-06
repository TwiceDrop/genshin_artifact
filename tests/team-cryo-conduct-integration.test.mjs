import test from 'node:test';
import assert from 'node:assert/strict';
import {createActionAxis} from '../beta-data/team-engine/action-config.mjs';
import {actionCastTimings} from '../beta-data/team-engine/action-cast-preview.mjs';
import {compileActionAxis} from '../beta-data/team-engine/timeline.mjs';
import {createTeamDpsEvaluator} from '../beta-data/team-dps-evaluator.mjs';
import {action as a,switchTo as sw} from './helpers/team-vesna-fixture.mjs';
import {fixture,weapon} from '../beta-tools/interface-audit-7108.mjs';
import {normalizeEnemy} from '../beta-data/enemy-interface.mjs';
import {nativeEventTrace,compareEventValues} from './helpers/team-dps-result-comparison.mjs';
const {api}=await import('../beta-tools/runtime-team-dps-graph.mjs');

function team(rows,names=['Anastasya','Danica','Diona','AetherCryo']){
 const profiles=names.map((name,r)=>{
  const p=fixture(name);
  p.weapon=weapon(['HuntersBow','WasterGreatsword','HuntersBow','DullBlade'][r]);
  Object.assign(p.character,{constellation:0,skill1:9,skill2:9,skill3:9});
  p.buffs=[];
  p.artifacts=p.artifacts.map((g,i)=>({...g,id:100*r+i+1,set_name:'Empty'}));
  return p;
 });
 const axis=createActionAxis('four-cryo-conduct',names);
 axis.timeline=rows;
 return {single_interfaces:profiles,team_dps:{axis,enemy:normalizeEnemy({level:100}),enemy_count:1,damage_scope:'all'}};
}
const plan=x=>compileActionAxis(x.team_dps.axis,x.single_interfaces,x.team_dps);
const times=(r,role,index)=>r.events.filter(e=>e.role===role&&e.index===index&&e.enabled!==0).map(e=>Math.round(e.time*1000)/1000);

test('四个角色可以在同一自定义轴施放技能，并用各自的原生伤害结算',()=>{
 const x=team([a('diona',2,'skill.hold',0),a('traveler',3,'skill',1),a('danica',1,'skill',5),a('queen',0,'skill.hold',6),a('normal',0,'normal.2',6.5),sw('end',0,8)]);
 const timeline=plan(x);
 assert.deepEqual(times(timeline,2,10),[.683,.7,.717,.733,.75]);
 assert.deepEqual(times(timeline,3,10),[1.317]);
 assert.deepEqual(times(timeline,3,11),[4.283,4.483]);
 assert.deepEqual(times(timeline,1,9),[5]);
 assert.deepEqual(times(timeline,0,11),[6]);
 const result=createTeamDpsEvaluator(api,x).evaluate(x.single_interfaces.map(p=>p.artifacts),true);
 assert.ok(result.character_damage.every(c=>c.expectation>0));
});

test('迪奥娜爆发酒瓶和后台治疗按命中时间并跟随受益人的站场',()=>{
 const x=team([a('q',2,'burst',0),sw('queen',0,1),sw('maid',1,5),sw('end',1,14)]);
 const timeline=plan(x);
 assert.deepEqual(times(timeline,2,12),[.967]);
 assert.deepEqual(times(timeline,2,13),[2.967,4.967,6.967,8.967,10.967,12.967]);
 assert.deepEqual(timeline.heals.filter(h=>h.role===2).map(h=>h.recipients),[[0],[0],[1],[1],[1],[1]]);
});

test('护持只在心意满后切入时触发，普通战技不重置已存定锚',()=>{
 const x=team([a('anchor',1,'skill',0),a('ice-first',2,'charged',1),a('ice-second',3,'skill',2),sw('guard',1,3),
  a('recast',1,'skill',21),sw('queen',0,22),sw('end',0,30)]);
 const timeline=plan(x);
 assert.deepEqual(times(timeline,1,10),[3.5]);
 assert.deepEqual(times(timeline,1,12).slice(0,1),[1]);
 assert.deepEqual(timeline.resources.filter(e=>e.resource==='danica.heart'&&e.reason==='teammate').map(e=>e.after).slice(0,2),[50,100]);
 assert.equal(timeline.characterState(1,{time:24,rootOrder:Infinity}).anchorUntil,28.5);
});

test('荣耀普攻缩短封存，三段裁灭使用 7.2.54 的单段倍率',()=>{
 const rows=[a('anchor',1,'skill',0),a('hold',0,'skill.hold',1),a('q',0,'burst',2),
  ...[4.1,5,6,7,8].map((t,i)=>a('normal'+i,0,'normal.'+(i+1),t)),
  a('release1',0,'skill.release',8.6),a('release2',0,'skill.release',9.1),a('release3',0,'skill.release',10),sw('end',0,13)];
 const x=team(rows);
 const timeline=plan(x);
 assert.deepEqual(times(timeline,0,28),[9,9,9,9,9]);
 assert.deepEqual(times(timeline,0,29),[9]);
 assert.deepEqual(times(timeline,0,30),[9.7]);
 assert.deepEqual(times(timeline,0,31),[11.9]);
 const result=createTeamDpsEvaluator(api,x).evaluate(x.single_interfaces.map(p=>p.artifacts),true);
 const first=result.hits.find(e=>e.index===29&&e.role===0);
 assert.equal(first.analysis.direct_stellarconduct_ratio['技能倍率'],1.2024);
});

test('冰晶真实命中积攒寒辉，满层冰主爆发释放五段',()=>{
 const x=team([a('star',3,'skill',0),a('q',3,'burst',16),sw('end',3,19)],['Anastasya','Danica','Diona','LumineCryo']);
 x.single_interfaces[3].character.constellation=4;
 const timeline=plan(x);
 assert.deepEqual(times(timeline,3,11).slice(0,2),[3.283,3.483]);
 assert.deepEqual(timeline.resources.filter(e=>e.reason==='burst'&&e.resource==='cryoTraveler.frostglow').map(e=>[e.before,e.after]),[[8,0]]);
 assert.equal(times(timeline,3,12).length,5);
});

test('同队在四人轴编译入口可重算候选且保持原生伤害一致',async()=>{
 const {readFileSync}=await import('node:fs');
 const {compileTeamDpsExpression}=await import('../beta-data/team-dps-program.mjs');
 const {createTeamDpsComputation}=await import('../beta-data/team-dps-computation.mjs');
 const {capturedTeamGraph}=await import('../beta-data/team-dps-graph-reader.mjs');
 const read=name=>JSON.parse(readFileSync(new URL('../beta-data/team-dps-native/'+name+'.json',import.meta.url)));
 const resources={capture:capturedTeamGraph,libraries:[read('native-functions'),read('extension-functions')],extensionSlots:read('extension-slots')};
 const x=team([a('diona',2,'skill.hold',0),a('traveler',3,'skill',1),a('danica',1,'skill',2),
  a('order',1,'clean.order',2.7),a('maid-burst',1,'burst',2.9),a('tap',0,'skill',3.2),a('queen',0,'skill.hold',3.5),
  a('normal',0,'normal.2',4),sw('end',0,7)]);
 x.single_interfaces[0].character.constellation=2;
 x.single_interfaces[1].character.constellation=6;
 const A=x.single_interfaces.map(p=>p.artifacts),B=structuredClone(A);
 B[0][0].id+=1000;B[0][0].sub_stats.push(['ATKFixed',300]);
 B[1][0].id+=1000;B[1][0].sub_stats.push(['ATKFixed',300],['ElementalMastery',80]);
 const artifacts=[...A.flat(),B[0][0],B[1][0]],model=compileTeamDpsExpression(api,x,artifacts,resources,undefined,{trace:true}),run=createTeamDpsComputation(model,artifacts);
 const scalar=createTeamDpsEvaluator(api,x);
 try{
  const results=(await run.score([A,B,A].map(team=>team.map(build=>build.map(g=>g.id))),{detail:true})).results;
  [A,B,A].forEach((team,i)=>{
   const expected=scalar.evaluate(team,true);
   compareEventValues(results[i].eventTrace,nativeEventTrace(expected));
   assert.ok(Math.abs(results[i].expectation-expected.expectation)<1e-7*Math.max(1,expected.expectation),JSON.stringify({candidate:i,compiled:results[i].expectation,expected:expected.expectation}));
  });
  assert.ok(results[1].expectation>results[0].expectation);
  const order=scalar.evaluate(A,true).hits.find(e=>e.role===1&&e.index===23);
  assert.ok(order?.atk>0);
  assert.ok(Math.abs(order.flat-5*order.atk)<1e-7);
  const maidStar=scalar.evaluate(A,true).hits.find(e=>e.role===1&&e.index===19);
  assert.ok(maidStar?.analysis.critical_damage_stellarconduct['安娜丝塔夏·星耀祝礼与加护']>=.5);
 }finally{run.dispose();}
});

test('银昼的续时与回能独立，春潮可由星超导反应开启第二阶段',async()=>{
 const {createCombatHistory}=await import('../beta-data/team-engine/combat-history.mjs');
 const {scalarMath}=await import('../beta-data/team-dps-numeric-rules.mjs');
 const {signatureState}=await import('../beta-data/equipment-stellar-rules.mjs');
 const {equipmentEnergy}=await import('../beta-data/equipment-combat-facts.mjs');
 const x=team([]),profiles=x.single_interfaces;
 profiles[0].weapon=weapon('Silverdawn');profiles[1].weapon=weapon('TorrentsOfSpring');
 const star=(time,role,element)=>({kind:'hit',time,role,element,damageModel:'direct.stellarConduct',rootOrder:0});
 const cast={kind:'cast',action:'burst',time:0,role:0,rootOrder:0};
 const stars=[star(5,0,'Cryo'),star(5.05,0,'Cryo'),star(17,0,'Cryo'),star(23,0,'Cryo')];
 const args={math:scalarMath,history:createCombatHistory(),hits:stars,reactions:[],casts:[cast]};
 assert.equal(signatureState(profiles[0].weapon,{time:8,rootOrder:0},args).attack,.4);
 assert.equal(signatureState(profiles[0].weapon,{time:9,rootOrder:0},args).attack,0);
 const energy=equipmentEnergy(profiles,{roots:[cast],events:stars,resources:[]});
 assert.equal(energy.at(0,{time:22,rootOrder:0}).current,10);
 assert.equal(energy.at(0,{time:24,rootOrder:0}).current,20);
 const electro={kind:'hit',time:1,role:1,element:'Electro',rootOrder:0};
 const triggered={kind:'reaction',time:2,role:1,reaction:'StellarConduct',elements:['Cryo','Electro'],rootOrder:0};
 const spring={...args,hits:[electro],reactions:[triggered],casts:[]};
 const at=t=>signatureState(profiles[1].weapon,{time:t,rootOrder:0},spring);
 assert.equal(at(1.5).conduct,.2);assert.equal(at(2.5).conduct,.4);
 assert.equal(at(2.5).attack,.16);assert.equal(at(16).conduct,0);
});

test('仓库样例可导入，银昼和春潮由命中事件自动结算',async()=>{
 const {readFileSync}=await import('node:fs');
 const {validateActionAxis}=await import('../beta-data/team-engine/action-config.mjs');
 const x=team([]);
 x.team_dps.axis=validateActionAxis(JSON.parse(readFileSync(new URL('../examples/team-dps/anastasya-cryo-conduct.json',import.meta.url))));
 const builds=x.single_interfaces.map(p=>p.artifacts);
 x.single_interfaces[0].weapon=weapon('Silverdawn');x.single_interfaces[1].weapon=weapon('TorrentsOfSpring');
 const result=createTeamDpsEvaluator(api,x).evaluate(builds,true);
 const judgments=result.hits.filter(e=>e.role===0&&[29,30,31].includes(e.index));
 assert.deepEqual(judgments.map(e=>e.index),[29,30,31]);
 assert.ok(judgments[0].analysis.atk['银昼·白冕的遗礼']>0);
 assert.equal(judgments[0].analysis.direct_stellarconduct_compose['春潮·侍者的律准'],.4);
 assert.equal(result.hits.filter(e=>e.role===1&&e.index===10).length,1);
});


test('相邻动作使用实测恢复帧，迪奥娜换人后的酒瓶仍在第 58 帧命中',()=>{
 const x=team([a('hold',2,'skill.hold',0),a('burst',2,'burst',1.117),a('recast',2,'skill.hold',2.184),
  a('traveler',3,'skill',3),a('trav-q',3,'burst',3.55),a('charge',3,'charged',4.8),sw('end',0,6)]);
 const timeline=plan(x),timings=actionCastTimings(timeline,x.single_interfaces);
 assert.deepEqual(Object.fromEntries(timings.map(({id,frames})=>[id,frames])),
  {hold:67,burst:64,recast:45,traveler:33,'trav-q':75,charge:44});
 assert.deepEqual(times(timeline,2,12),[2.084]);
});

test('冰凝首段实际命中时才加寒辉，爆发到释放帧才扣层',()=>{
 const x=team([a('anchor',1,'skill',0),a('hold',0,'skill.hold',1),
  a('lance-one',0,'normal.1',2),a('lance-two',0,'normal.2',4.6),a('lance-three',0,'normal.3',7.2),
  a('freeze',3,'charged',8.5),a('burst',3,'burst',9.2),sw('end',0,12)]);
 const timeline=plan(x);
 assert.deepEqual(times(timeline,3,15),[8.667]);
 assert.deepEqual(times(timeline,3,16),[8.85]);
 const glow=timeline.resources.filter(e=>e.resource==='cryoTraveler.frostglow');
 assert.deepEqual(glow.map(e=>[e.reason,Math.round(e.time*1000)/1000,e.before,e.after]),
  [['freezingIce',8.667,0,2],['burst',9.8,2,0]]);
});
