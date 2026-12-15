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
