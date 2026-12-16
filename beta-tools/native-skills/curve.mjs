// Compare each budget independently, including displayed panels and ties.
import assert from 'node:assert/strict'
import {api} from '../runtime.mjs'
import {fixture} from '../interface-audit-7108.mjs'
import {nativeBatch} from '../native-stream.mjs'
import {computeCurve, createDamageEvaluator, STATS} from '../../src/algorithms/stat-gain/curve.mjs'

const jobs = []
for (const [name, index, reaction, infusion] of [
  ['Amber', 0, 'normal'], ['Kaeya', 0, 'melt', 'Cryo'],
  ['Mona', 0, 'vaporize'], ['Alhaitham', 12, 'spread'],
]) {
  const {character, weapon, buffs, artifacts, enemy, artifact_config, skill} = fixture(name)
  skill.index = index
  const input = {character, weapon, buffs, artifacts, enemy, artifact_config}
  if (name === 'Amber') input.artifacts = []
  for (const tier of ['average', 'max']) {
    const stats = STATS.slice(0, tier === 'average' ? 4 : 10).map(s => s.key)
    const options = {tier, stats, maxRolls: tier === 'max' ? 2 : 6}
    jobs.push({operation: 'curve', input, skill, reaction, infusion, options})
  }
}
const replies = nativeBatch(process.argv[2], jobs)
let points = 0, evaluations = 0
const near = (value, expected, name) => assert.ok(Math.abs(value - expected) <= 1e-8 * Math.max(1,Math.abs(expected)), name + ' ' + value + ' != ' + expected)
for (const [i, job] of jobs.entries()) {
  const {input, reaction, infusion, skill, options} = job
  const label = input.character.name + ' ' + options.tier
  const r = replies[i]
  assert.equal(r.complete, true, label + ' ' + JSON.stringify(r.error))
  const ev = createDamageEvaluator(api, {...input,skill}, reaction, infusion, options.stats, options.tier)
  const reference = computeCurve(ev.evaluate, options)
  assert.equal(r.evaluations,reference.evaluations,label)
  evaluations += r.evaluations
  for (const point of reference.points) {
    const value = r.points[point.rolls]
    for (const key of ['damage', 'gain', 'marginal']) near(value[key],point[key],label + ' ' + key)
    assert.deepEqual(value.allocation, point.allocation, label)
    for (const [key, expected] of Object.entries(ev.panel(point.allocation))) near(value.panel[key],expected,label + ' panel.' + key)
    points++
  }
}
console.log({curves: jobs.length, points, evaluations})
