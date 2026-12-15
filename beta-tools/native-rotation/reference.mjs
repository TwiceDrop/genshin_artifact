// The fixtures are read by native integration tests only. No action or
// combat code in the Rust crate imports this file or reads these observations.
import fs from 'node:fs'
import assert from 'node:assert/strict'
import {fixture} from '../interface-audit-7108.mjs'
import {changeTeamConstellation} from '../../beta-data/team-dps-character-rules.mjs'
import {compileActionAxis} from '../../beta-data/team-engine/timeline.mjs'
import {compareEvents} from '../../beta-data/team-engine/event-order.mjs'

const source = new URL('../../examples/team-dps/', import.meta.url)
const output = new URL('../../docs/specs/native-rust-kernel/baseline/rotation-events.json',import.meta.url)
const tick = seconds => {
  const n = Math.round(seconds * 3000)
  assert.ok(Number.isSafeInteger(n) && Math.abs(n/3000-seconds) < 1e-9, 'off-grid time '+seconds)
  return n
}
const cases = {}
const summary = []
for (const file of fs.readdirSync(source).sort().filter(f=>f.endsWith('.json'))) {
  const axis = JSON.parse(fs.readFileSync(new URL(file,source),'utf8'))
  if (axis.format!=='mona-action-axis' || file==='zibai-lunar-crystallize.json') continue
  for (const constellation of [0,6]) {
    const profiles=axis.members.map(({character})=>{
      const single=fixture(character)
      changeTeamConstellation(single.character,constellation)
      return single
    })
    const plan=compileActionAxis(axis,profiles,{enemy_count:1,damage_scope:'all'})
    const live = e=>(e.enabled??true) && (e.time<plan.duration || e.time===plan.duration&&axis.endHit==='include')
    const hits=plan.events.filter(e=>live(e)&&!e.reactionDamage).sort(compareEvents)
      .map(e=>[tick(e.time),e.role,e.index,e.element,e.damageModel??null,e.application?.gauge??null,e.application?.group??null])
    const heals=plan.heals.filter(live).sort(compareEvents).map(e=>[tick(e.time),e.role,e.recipients])
    const drains=plan.hpDrains.filter(live).sort(compareEvents).map(e=>[tick(e.time),e.role,e.hpDrain])
    const key=file.slice(0,-5)+'/'+constellation
    const characters=profiles.map(({character:c})=>({...c,params:{}}))
    cases[key]={characters,end:tick(plan.duration),hits,heals,drains}
    summary.push({key,end:tick(plan.duration),hits:hits.length,heals:heals.length,drains:drains.length})
  }
}
if (process.argv.includes('--write')) {
  const rows=Object.entries(cases).map(([name,trace])=>{
    const fields=Object.entries(trace).map(([key,value])=>{
      const data=Array.isArray(value)&&value.length
        ? '[\n      '+value.map(v=>JSON.stringify(v)).join(',\n      ')+'\n    ]'
        : JSON.stringify(value)
      return '    '+JSON.stringify(key)+': '+data
    })
    return '  '+JSON.stringify(name)+': {\n'+fields.join(',\n')+'\n  }'
  })
  fs.writeFileSync(output,'{\n'+rows.join(',\n')+'\n}\n')
} else {
  assert.deepEqual(cases,JSON.parse(fs.readFileSync(output,'utf8')))
}
console.table(summary)
