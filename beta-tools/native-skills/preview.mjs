// The current page requests every visible skill at once. Compare all of
// these branches with the separate hit entry and the original visibility list.
import assert from 'node:assert/strict'
import {api,data} from '../runtime.mjs'
import {fixture,chars} from '../interface-audit-7108.mjs'
import {phases,roles as special} from '../native-branches/fixtures.mjs'
import {nativeBatch} from '../native-stream.mjs'
import {visibleDamageReactionKeys} from '../../src/algorithms/reaction-labels.mjs'
const exe = process.argv[2]
const requests = [], records = [], errors = []
let hits=0, profiles=0, inactive=0, panels=0
for (const role of Object.keys(chars)) {
  for (const [phase, opts] of phases[role]??[['default',{}]]) {
    const {character, weapon, artifacts, artifact_config, buffs, enemy, skill} = fixture(role)
    if (special.includes(role)) character.constellation=6
    if (Object.keys(opts).length) Object.assign(character.params[role],opts)
    const skills = Object.keys(data.skillNames[role]).map(i => ({...skill,index:Number(i)}))
    const input = {character, weapon, artifacts, artifact_config, buffs, enemy}
    const preview = requests.push({operation:'character_preview', input, skills})-1
    const panel = requests.push({operation:'panel', input})-1
    records.push({role,phase,preview,panel,expected:skills.map(skill=>{
      const old = api.CalculatorInterface.get_damage_analysis({...input,skill},null)
      const visible = visibleDamageReactionKeys(old).filter(k=>!special.includes(role)||old[k].expectation)
      if (special.includes(role) && !old.normal?.expectation && !old.stellar_detail && ['Mitya','Danica'].includes(role) && visible.every(k=>k==='aggravate')) return []
      return visible.map(branch => [branch,requests.push({operation:'hit',input,skill,branch})-1])
    })})
  }
}
const result=nativeBatch(exe,requests)
for (const {role, phase, preview, panel, expected} of records) {
  const r=result[preview], p=result[panel]
  assert.equal(r.error,undefined,role+' '+JSON.stringify(r.error))
  for (const [name, entries] of Object.entries(r.attributes)) {
    const value=Object.values(entries).reduce((a,b)=>a+b,0)
    if(Math.abs(value-p[name])>1e-9*Math.max(1,Math.abs(p[name])))errors.push({role,phase,name,value,total:p[name]})
    panels++
  }
  profiles++
  for (const [i,branches] of expected.entries()) {
    const item = r.analyses[i]
    if(!branches.length && item.error){ inactive++; continue }
    const rows = item.results || []
    for (const [branch,id] of branches) {
      const reference = result[id]
      const found=rows.find(v=>v[branch])
      if (reference.error || !found || found[branch].expectation!==reference[branch].expectation) {
        errors.push({role,phase,i,branch,error:item.error||reference.error})
      } else hits++
    }
    if (rows.length>branches.length) errors.push({role,phase,i,extra:rows.length-branches.length})
  }
}
console.log({profiles,hits,panels,inactive,issues:errors.length})
if(errors.length){ console.error(errors.slice(0,12));process.exitCode=1 }
