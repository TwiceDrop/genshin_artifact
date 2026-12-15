// Extract declarations only. No profile, action axis, combat plugin or
// expected event trace is evaluated by this generator.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import {characterPackages} from '../../beta-data/team-engine/character-packages.mjs'

const file = new URL('../../native-kernel/src/rotation/actions.json', import.meta.url)
const rows = {}
for (const rule of Object.values(characterPackages)) {
  const actions = {}
  for (const entry of rule.actions) {
    const ticks = (entry.endOffsetMs ?? 0) * 3
    assert.ok(Math.abs(ticks - Math.round(ticks)) < 1e-8, rule.id + '/' + entry.id)
    assert.ok(!Object.hasOwn(actions, entry.id))
    const parameters = Object.fromEntries((entry.parameters ?? []).map(p =>
      [p.key, {min:p.min, max:p.max, integer:!!p.integer}]))
    // Declared animation size with no preceding cast. Temporary stances,
    // recasts and following-action transitions are resolved in Rust.
    const frames = rule.castFrames?.({actionId:entry.id,time:0,role:0},
      {covered:()=>false,characterState:()=>({})},{level:1,ascend:false})
    if (frames !== undefined) assert.ok(Number.isInteger(frames) && frames > 0)
    actions[entry.id] = {offset: Math.round(ticks), parameters, ...(frames===undefined?{}:{frames})}
  }
  rows[rule.id] = {
    element:rule.element, moonsign:!!rule.moonsign,
    lunar:!!rule.enablesLunarCrystallize, conduct:!!rule.enablesStellarConduct,
    swirl:!!rule.enablesStellarSwirl, replaces:!!rule.replacesStellarPrism,
    actions,
  }
}
const source = '{\n' + Object.entries(rows).map(([key,value]) => {
  const {actions, ...metadata} = value
  const items = Object.entries(actions).map(([id,info])=>'      '+JSON.stringify(id)+': '+JSON.stringify(info))
  return '  '+JSON.stringify(key)+': '+JSON.stringify(metadata).slice(0,-1)+',\n    "actions": {\n'+items.join(',\n')+'\n    }\n  }'
}).join(',\n')+'\n}\n'
assert.deepEqual(JSON.parse(source),rows)
if (process.argv.includes('--write')) fs.writeFileSync(file,source)
else assert.deepEqual(JSON.parse(fs.readFileSync(file, 'utf8')), rows)
console.log(Object.keys(rows).length + ' registered characters, '+
  Object.values(rows).reduce((sum,rule)=>sum+Object.keys(rule.actions).length,0)+' action identifiers.')
