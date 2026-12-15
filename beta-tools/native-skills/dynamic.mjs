import assert from 'node:assert/strict'
import {api} from '../runtime.mjs'
import {fixture,sets} from '../interface-audit-7108.mjs'
import {nativeBatch} from '../native-stream.mjs'
import {roundingBuild, latestRoundingBuild} from '../../tests/fixtures/dynamic-score-rounding.mjs'
import {createMonaScoreService} from '../../src/algorithms/artifact-score/service.mjs'
import {scoreRequest} from '../../src/native/scoring.mjs'

const both = ['A','B']
const requests = [], originals = []
const names = Object.values(sets).filter(s => s.maxStar===5 && ['flower','feather','sand','cup','head'].every(k=>s[k])).map(s => s.name2)
const source = 'prop a = Amber.atk\nresult = a'
for (const basis of both) {
  for (const dsl of [true,false]) {
    const {character,weapon,skill,enemy,buffs,artifact_config,target_function} = fixture('Amber')
    const artifacts = dsl ? latestRoundingBuild('GladiatorsFinale') : roundingBuild('GladiatorsFinale')
    const input = {character, weapon, buffs, enemy, artifact_config, artifacts}
    const objective = dsl ? {kind:'dsl', source} : {kind:'skill', skill, reaction:'normal'}
    const constraints = dsl ? {set_mode:'Any',recharge_min:1.25}
      : {set_mode:{Set4:'GladiatorsFinale'}, panel_max:{recharge:2.1}}
    const search = {starts:1, passes:2, finalists:1}
    const req = {input, objective, basis, sets:names, constraints, search}
    originals.push({...req, input:{...input, skill, target_function:{...target_function,use_dsl:dsl,dsl_source:source}},
      objective:dsl ? {kind:'dsl'} : {kind:'skill', reaction:'normal', infusion:'None'}})
    requests.push(scoreRequest(originals.at(-1)))
  }
}
const native = nativeBatch(process.argv[2],requests)
let fields=0
function compare(actual,expected,path) {
  if (typeof expected==='number') {
    assert.ok(Number.isFinite(actual)&&Math.abs(actual-expected)<=1e-8*Math.max(1,Math.abs(expected)),path+' '+actual+' != '+expected)
    fields++
  } else if (expected===null || typeof expected!=='object') {
    assert.equal(actual,expected,path)
  } else {
    if(Array.isArray(expected))assert.equal(actual.length,expected.length,path)
    for (const [key,value] of Object.entries(expected)) compare(actual[key],value,path+'.'+key)
  }
}
function comparison(request) {
  // The published DSL prints its variable and character list for each
  // individual substitution. Keep diagnostics other than those two lists.
  const log = console.log
  console.log = (...args) => {
    const [names] = args
    if (args.length === 1 && (names === '[Amber]' || names === '["a"]')) return
    log(...args)
  }
  try { return createMonaScoreService(api).score(request) }
  finally { console.log = log }
}
for (const [i,result] of native.entries()) {
  const label = requests[i].basis + ' ' + requests[i].objective.kind
  assert.equal(result.error,undefined,JSON.stringify(result.error))
  const {conditions,timing,...expected} = comparison(originals[i])
  compare(result,expected,label)
  console.log(label,'evaluations',result.timing.evaluations,'current',result.currentDamage,'reference',result.referenceDamage,'score',result.score)
}
console.log({sets:names.length, fields})
