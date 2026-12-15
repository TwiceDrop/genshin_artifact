// Public manual BUFF schema compared at its contribution boundary. This is
// an offline oracle only. It does not provide results to the Rust library.
import {readFileSync} from 'node:fs'
import {nativeBatch} from './native-stream.mjs'
import {CHARACTER_EFFECT_RULES} from '../beta-data/character-effect-rules.mjs'
import {EXTENSION_BUFF_REGISTRY} from '../beta-data/extension-buffs.mjs'
import {BUFF_RULE_SCHEMA} from '../beta-data/buff-rule-schema.mjs'
import {previewBuffValues,PREVIEW_BUFFS} from '../beta-data/preview-7201-buffs.mjs'

const executable = process.argv[2]
if (!executable) throw Error('Expected path to mona-native')
const {input:sample} = JSON.parse(readFileSync(new URL('../native-kernel/examples/citlali.json',import.meta.url)))
const cases = []
const unexpected = []
const aliases = {CriticalBase:'CriticalRate',CriticalDamageBase:'CriticalDamage',EnhanceSwirlBase:'EnhanceSwirl'}
const keyOf = key => aliases[key] ?? key.replace(/^Bonus(Anemo|Hydro|Pyro|Geo|Electro|Cryo|Physical|Dendro)$/, '$1Bonus')
const dual = ['OdetteMarvelousSplendor','OdetteC4SnowSwanDream','OdetteC6MarvelousSplendor','DionaC6StellarConduct','EnhanceStellarGlimmerReaction','ElevateStellarGlimmerReaction','HeartOfTheFurnace4']
const modes = ['editor','active','off-field']
for (const name of new Set([...Object.keys(BUFF_RULE_SCHEMA), ...Object.keys(CHARACTER_EFFECT_RULES)])) {
  const shared = name.replace(/^LumineCryo/,'AetherCryo')
  if (!EXTENSION_BUFF_REGISTRY.has(shared) && !PREVIEW_BUFFS[name]) continue
  for (const mode of modes) {
    const args = {}
    for (const f of BUFF_RULE_SCHEMA[name]?.fields ?? []) {
      args[f.name] = f.default
      if (mode==='editor') continue
      if (f.type==='bool') args[f.name] = mode==='active'
      if (f.type==='element8multi') args[f.name] = ['Hydro','Geo','Electro']
      if (f.type==='option') args[f.name] = f.optionCount-1
      if (f.name==='p') args[f.name]=175
      if (f.name==='rate' && !['SpinMoonSerenade','RealmMirrorNight'].includes(name)) args[f.name]=0.5
      if (['int','intInput'].includes(f.type) && f.max !== undefined) args[f.name]=f.max
    }
    if (name.startsWith('Durin') && 'reaction_element' in args) args.reaction_element=2
    if (name==='LinneaC1') args.hit_mode=0
    if (mode==='off-field') args.recipient_on_field=false
    const input = {...sample,artifacts:[],buffs:[{name,config:{[name]:args},source:'test-source'}],
      team_effects:{recipient_on_field:mode!=='off-field'}}
    let expected, error
    try {
      expected = PREVIEW_BUFFS[name] ? previewBuffValues(name,args,input)
          : EXTENSION_BUFF_REGISTRY.compile({name:shared,config:{[shared]:args}}, input)[0]?.config.ExtensionEffect.values ?? {}
    } catch(e) {error=e.message}
    if (expected && dual.includes(name)) {
      if (expected.StellarSwirlBonus) expected.EnhanceStellarSuperconduct=(expected.EnhanceStellarSuperconduct??0)+expected.StellarSwirlBonus
      if (expected.StellarSwirlElevation) expected.StellarConductElevation=(expected.StellarConductElevation??0)+expected.StellarSwirlElevation
    }
    cases.push({name, mode, expected, error, request:{operation:'panel',input}})
  }
}
const output = nativeBatch(executable,cases.map(c=>c.request))
for (const [i,{name,mode,expected,error}] of cases.entries()) {
  const result=output[i]
  if (result.error || error) {
    if (!result.error || !error) unexpected.push({name,mode,error,actual:result.error})
    continue
  }
  const values={}
  for (const entry of result.sources) {
    if (entry.source==='test-source'||entry.source===name) values[entry.stat]=(values[entry.stat]??0)+entry.amount
  }
  const goal=Object.fromEntries(Object.entries(expected).map(([k,v])=>[keyOf(k),v]))
  for (const key of new Set([...Object.keys(values),...Object.keys(goal)])) {
    if (Math.abs((values[key]??0)-(goal[key]??0))>1e-9) unexpected.push({name,mode,key,actual:values[key],expected:goal[key]})
  }
}
console.log(JSON.stringify({names:new Set(cases.map(c=>c.name)).size, cases:cases.length, rejected:cases.filter(c=>c.error).length, discrepancies:unexpected.length}))
if (unexpected.length) { console.error(JSON.stringify(unexpected.slice(0,12)));process.exitCode=1 }
