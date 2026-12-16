// Every saved default target is scored alone, in a search and with an extra roll.
import assert from 'node:assert/strict'
import {nativeTargetFunctionData as targets} from '../../src/assets/target_function.js'
import {fixture} from '../interface-audit-7108.mjs'
import {nativeBatch} from '../native-stream.mjs'

const requests = [], names = Object.keys(targets)
for (const name of names) {
  const owner = targets[name].for
  const {character, weapon, buffs, artifacts, artifact_config, enemy, target_function} =
    fixture(owner === 'common' ? 'Mona' : owner, name)
  const goal = name === 'CynoStellarConduct'
    ? {name, params: 'NoConfig', use_dsl: false, dsl_source: ''} : target_function
  const input = {character, weapon, buffs, artifacts, artifact_config, enemy}
  const other = {...artifacts[2], id: 6, main_stat: ['ElementalMastery', 187]}
  const swapped = artifacts.map((piece, i) => i === 2 ? other : piece)
  const added = structuredClone(artifacts)
  added[1].sub_stats.push(['ATKPercentage', 0.058])
  for (const pieces of [artifacts, swapped, added]) {
    requests.push({operation: 'score', input: {...input, artifacts: pieces}, goal})
  }
  for (const [algorithm, threads] of [['exhaustive', 1], ['bounded', 2]]) {
    requests.push({operation: 'search', goal, input, inventory: [...artifacts, other],
      algorithm, threads, limit: 2, verify: true})
  }
  requests.push({operation: 'gain', goal, input, stat: 'ATKPercentage', step: 0.058, count: 1})
}
const results = nativeBatch(process.argv[2], requests)
for (const [i, name] of names.entries()) {
  const slice = results.slice(i * 6, (i + 1) * 6)
  for (const r of slice) assert.ifError(r.error ? Error(name + ' ' + JSON.stringify(r.error)) : null)
  const [base, swap, bonus, single, multi, gain] = slice
  const expected = [[3, base.value], [6, swap.value]].sort((a,b) => b[1]-a[1] || a[0]-b[0])
  for (const r of [single, multi]) {
    assert.equal(r.complete, true, name)
    assert.equal(r.verified, 2, name)
    assert.equal(r.rechecked, 2, name)
    assert.deepEqual(r.rows.map(row => [row.ids[2], row.value]), expected, name)
  }
  assert.equal(gain.base, base.value, name)
  assert.ok(Math.abs(gain.points[0].value - bonus.value) < 1e-9 * Math.max(1, Math.abs(bonus.value)), name)
}
console.log({targets: names.length, rankings: names.length * 2, candidates: names.length * 4, gain: names.length})
