// Only the cross-kernel comparison uses the released calculator. Raw fixture
// inputs are projected before the JS runtime can apply its team normalization.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import {api} from '../runtime.mjs'
import {fixture} from '../interface-audit-7108.mjs'
import {changeTeamConstellation} from '../../beta-data/team-dps-character-rules.mjs'
import {createTeamDpsEvaluator} from '../../beta-data/team-dps-evaluator.mjs'
import {normalizeEnemy} from '../../beta-data/enemy-interface.mjs'

const base = new URL('../../docs/specs/native-rust-kernel/baseline/', import.meta.url)
const examples = new URL('../../examples/team-dps/', import.meta.url)
const enemy = normalizeEnemy({level:100})

function save(name, data) {
  const file = new URL(name+'.json', base)
  if (process.argv.includes('--write')) {
    const text=JSON.stringify(data,null,2).replace(/\[\s*[-\d][-.\de,\s+null]*\]/g,s=>JSON.stringify(JSON.parse(s)))
    fs.writeFileSync(file,text+'\n')
  } else {
    assert.deepEqual(JSON.parse(fs.readFileSync(file,'utf8')),data)
  }
}

// The team adapter granted Danica's guard ATK twice when calculating another
// actor's flat bonus. Reconstruct each term from the published breakdown and
// the actual guard owner's stats. Retain every unmodified row in 'hits'.
function singleGuard(hits) {
  const key='达妮卡·定锚与星耀祝礼'
  const sum=terms=>Object.values(terms).reduce((n,v)=>n+v,0)
  const owner=hits.find(h=>h.role===1&&h.index===19).analysis.atk
  const guard=owner['应是扫除之日']
  assert.ok(Math.abs(guard-.2*(owner['角色基础攻击']+owner['武器基础攻击']))<1e-8)
  const donor=sum(owner)-owner[key]
  const oldDonor=donor+guard
  const adjusted=[]
  for(const [i,h] of hits.entries()){
    const d=h.analysis,transfer=d.atk[key]
    if(h.role===1||!transfer)continue
    const attack=sum(d.atk)-transfer*guard/oldDonor
    if(!h.damageModel){
      adjusted.push([i,...[h.expectation,h.non_critical,h.critical].map(value=>value*attack/sum(d.atk))])
      continue
    }
    assert.equal(h.role,0)
    assert.equal(h.damageModel,'direct.stellarConduct')
    const base=d.direct_stellarconduct_base_compose
    assert.ok(Math.abs(base[key]-oldDonor*.00007)<1e-8)
    const baseBonus=sum(base)-base[key]-base['星耀祝礼']+donor*.00007+Math.min(.14,attack*.00007)
    const terms=d.direct_stellarconduct_compose
    const bonus=sum(terms)-(terms[key]?guard*.0001:0)
    const flat=sum(d.direct_stellarconduct_extra_fixed)*donor/oldDonor
    const scaling=attack*sum(d.direct_stellarconduct_ratio)*d.direct_stellarconduct_base_multiplier
    const multiplier=1+sum(d.stellar_glimmer_reaction_damage_multiplier)
    const elevation=1+sum(d.elevate_stellarconduct_compose)
    const resistance=1+(sum(d.res_minus)-.1)/2
    const non=(scaling*(1+baseBonus)*(1+bonus)*multiplier+flat)*elevation*resistance
    const cd=sum(d.critical_damage)+sum(d.critical_damage_stellarconduct)
    // The canonical expansion orders the ice contact before the final strike.
    const firstIce=h.index===20&&hits.some(k=>k.role===h.role&&k.index===15&&k.time===h.time)&&d.critical['双冰共鸣']===0
    const crit=sum(d.critical)+sum(d.critical_stellarconduct)+(firstIce?.15:0)
    adjusted.push([i,non*(1+cd*crit),non,non*(1+cd)])
  }
  return {guard,donor,adjusted}
}

function capture(file, constellations, edit) {
  const axis = JSON.parse(fs.readFileSync(new URL(file+'.json', examples),'utf8'))
  edit(axis)
  const profiles=axis.members.map(({character},role)=>{
    const p=fixture(character)
    changeTeamConstellation(p.character,constellations[role])
    p.artifacts.forEach((a,i)=>Object.assign(a,{id:100*role+i+1,set_name:'Empty'}))
    return p
  })
  const characters=profiles.map(p=>({...p.character,params:{}}))
  const rotation={axis,characters,freezable:[true],blizzard_strayer:[false,false,false,false],selections:[]}
  const team={rotation,profiles:profiles.map((p,i)=>({
    character:characters[i],weapon:p.weapon,artifacts:p.artifacts,buffs:[],enemy,
  }))}
  const request=structuredClone({operation:'team',team})
  const legacy={single_interfaces:profiles,team_dps:{axis,enemy_count:1,damage_scope:'all',enemy}}
  const result=createTeamDpsEvaluator(api,legacy).evaluate(profiles.map(p=>p.artifacts),true)
  const expected={
    damage:result.expectation,dps:result.dps,
    contributions:result.character_damage.map(r=>r.expectation),
    hits:result.hits.map(h=>[Math.round(h.time*3000),h.role,h.reactionDamage?null:h.index,h.expectation,h.non_critical,h.critical]),
  }
  if(file.startsWith('skirk-')){
    expected.health=result.hits.map(h=>[h.fanfare,h.furina_overflow,...h.hp_ratios])
  }
  if(!file.startsWith('zibai-'))expected.heals=result.heals.map(h=>[Math.round(h.time*3000),h.role,h.healingAmount,h.amount])
  if(file==='anastasya-cryo-conduct')expected.singleGuard=singleGuard(result.hits)
  console.log(file, constellations.join('/'),expected.hits.length,expected.damage,expected.dps)
  return {request,expected}
}

const lunar={}
for (const ms of [16400,16300]) {
  const {request,expected}=capture('zibai-lunar-crystallize',[1,0,0,6],axis=>{
    axis.timeline.find(r=>r.id==='normal-2-4').timeMs=ms
  })
  if (ms===16400) save('team-lunar-input', request)
  lunar[ms]=expected
}
save('team-lunar-scores',lunar)

const extremes={}
for (const c of [0,6]) {
  const {request,expected}=capture('zibai-lunar-crystallize',[c,c,c,c],()=>{})
  extremes[c]={characters:request.team.rotation.characters,...expected}
}
save('team-lunar-extremes',extremes)

for(const [id,file] of [['song','skirk-actions-prototype'],['omen','skirk-mona-actions-22s']]){
  const all={}
  for(const c of [0,6]){
    const {request,expected}=capture(file,[c,c,Math.min(c,3),c],()=>{})
    if(c===0) save('team-freeze-'+id+'-input', request)
    all[c]={characters:request.team.rotation.characters,...expected}
  }
  save('team-freeze-'+id+'-scores',all)
}

for(const [id,file] of [['hunter','sandrone-odette-actions'],['sakura','sandrone-yae-actions'],['beacon','mitya-c6-full-actions-18_3s'],['cryo','anastasya-cryo-conduct'],['swirl','vesna-default-19s'],['vortex','vesna-odette-burst-20_5s']]){
  const all={}
  for(const c of [0,6]){
    const {request,expected}=capture(file,[id==='beacon'?Math.min(c,5):c,c,c,c],()=>{})
    if(c===0) save('team-stellar-'+id+'-input',request)
    all[c]={characters:request.team.rotation.characters,...expected}
  }
  save('team-stellar-'+id+'-scores',all)
}
