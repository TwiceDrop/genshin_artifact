// Only this reference capture imports the existing JS / WASM calculators.
// The native replay consumes the projected contacts, never production code.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import {api} from '../runtime.mjs'
import {fixture} from '../interface-audit-7108.mjs'
import {changeTeamConstellation} from '../../beta-data/team-dps-character-rules.mjs'
import {parseTeamDpsConfiguration} from '../../beta-data/team-dps-config.mjs'
import {createTeamDpsEvaluator} from '../../beta-data/team-dps-evaluator.mjs'
import {normalizeEnemy} from '../../beta-data/enemy-interface.mjs'
import {compareEvents} from '../../beta-data/team-engine/event-order.mjs'
import {hitTargets} from '../../beta-data/team-engine/hit-targets.mjs'
import {compileActionAxis} from '../../beta-data/team-engine/timeline.mjs'
import {freezeInput} from '../../tests/helpers/team-freeze-fixture.mjs'
import {shatterInput} from '../../tests/helpers/team-shatter-fixture.mjs'
import {auraObserverInput} from '../../tests/helpers/team-aura-observer-fixture.mjs'
import {originalCryoInput} from '../../tests/helpers/team-original-cryo-fixture.mjs'
import {vesnaInput} from '../../tests/helpers/team-vesna-fixture.mjs'

const destination = new URL('../../docs/specs/native-rust-kernel/baseline/team-events.json', import.meta.url)
const source = new URL('../../examples/team-dps/zibai-lunar-crystallize.json', import.meta.url)

function lunar(timeMs) {
  const axis = parseTeamDpsConfiguration(fs.readFileSync(source, 'utf8'))
  axis.timeline.find(row => row.id === 'normal-2-4').timeMs = timeMs
  const single_interfaces = axis.members.map(({character}, r) => {
    const profile = fixture(character)
    changeTeamConstellation(profile.character, [1, 0, 0, 6][r])
    profile.artifacts.forEach((item, i) => Object.assign(item, {id: 100 * r + i + 1, set_name: 'Empty'}))
    return profile
  })
  return {single_interfaces, team_dps: {axis, enemy_count: 1, damage_scope: 'all', enemy: normalizeEnemy({level: 100})}}
}

// 3000 is the least common multiple of 60 fps and 1000 ms/s.
function ticks(seconds) {
  const n = Math.round(seconds * 3000)
  assert.ok(Number.isSafeInteger(n) && Math.abs(n / 3000 - seconds) < 1e-9, 'off-grid time ' + seconds)
  return n
}

function capture(input) {
  const {team_dps: settings, single_interfaces: profiles} = input
  const plan = compileActionAxis(settings.axis, profiles, settings)
  const result = createTeamDpsEvaluator(api, input).evaluate(profiles.map(p => p.artifacts), true)
  assert.equal(ticks(result.duration), ticks(plan.duration))
  assert.ok(Number.isFinite(result.expectation))
  const live = e => (e.enabled ?? true) && (e.time < plan.duration || e.time === plan.duration && plan.endHit === 'include')
  const identity = e => ({tick: ticks(e.time), role: e.role, targets: hitTargets(e, settings)})
  const sourceEvents = [...plan.events, ...plan.applications].filter(live).sort(compareEvents)
  const contacts = sourceEvents.filter(e => !e.reactionDamage && !e.monaBubble).map(e => {
    const app = e.application
    return {
      id: e.eventId, ...identity(e), root: e.rootOrder, order: e.order ?? 0, step: e.step ?? 0,
      kind: e.kind, element: e.element,
      ...(app && {gauge: app.gauge}),
      ...(app?.group && {group: app.group, hits: app.hits, interval: ticks(app.interval)}),
      ...(e.damageModel && {model: e.damageModel}),
      ...(e.noImpulse && {noImpulse: true}),
    }
  })
  const reactions = plan.reactionFacts.filter(live).sort(compareEvents).map(e => ({
    ...identity(e), type: e.reactionType, trigger: e.triggerActorId, step: e.step,
  }))
  const derived = sourceEvents.filter(e => e.reactionDamage || e.monaBubble).map(e => ({
    ...identity(e), type: e.monaBubble ? 'MonaBubble' : e.damageModel, element: e.element,
    ...(e.contributors && {roles: e.contributors.filter(c => c.enabled).map(c => c.role)}),
    ...(e.lunarSnapshot && {launch: ticks(e.lunarSnapshot.time), harmony: ticks(e.harmonyTime)}),
  }))
  const stateAt = time => plan.reactionAt({time, rootOrder: Infinity})
  const harmony = [...new Set(plan.reactionFacts.filter(live).map(e => stateAt(e.time).lastHarmony).filter(Number.isFinite))].map(ticks)
  const omen = (plan.windows.monaOmen ?? []).map(w => ({target: w.targetId, start: ticks(w.start), end: ticks(w.end)}))
  return {
    roles: profiles.map(({character: {name, constellation}}) => ({name, constellation})),
    enemyCount: settings.enemy_count, end: ticks(plan.duration), endHit: plan.endHit,
    expectation: Number(result.expectation.toFixed(6)), contacts, reactions, derived, harmony, omen,
  }
}

const cases = {
  freeze: capture(freezeInput()),
  mona: capture(auraObserverInput()),
  conduct: capture(originalCryoInput(true)),
  swirl: capture(vesnaInput()),
  lunar: capture(lunar(16400)),
  early: capture(lunar(16300)),
  retiredShatter: capture(shatterInput()),
  manualConduct: capture(originalCryoInput(false)),
}

// Keep these checks independent of the saved observation. The last harmony
// exists even when none of its three impacts fits inside the scoring window.
assert.deepEqual(cases.lunar.harmony, [16500, 27000, 38100, 49200, 61300])
assert.deepEqual(cases.early.harmony, [16500, 27000, 38100, 48900, 56799])
for (const [name, count] of [['lunar', 0], ['early', 3]]) {
  const {end, derived, harmony} = cases[name]
  assert.equal(end, 61500)
  assert.equal(derived.filter(e => e.harmony === harmony.at(-1)).length, count)
  for (const {tick, launch} of derived) assert.equal(tick - launch, 500)
}
assert.deepEqual(cases.mona.derived.map(e => e.tick), [317 * 50, 317 * 50])
assert.equal(cases.mona.omen[0].end, 316 * 50 + 15000)
assert.deepEqual(cases.swirl.derived.map(e => e.tick), [4650, 6300, 13550, 20100])
assert.ok(cases.conduct.reactions.every(e => e.type === 'StellarConduct'))
assert.equal(cases.conduct.reactions.length, 6)
assert.ok(cases.retiredShatter.derived.some(e => e.type === 'reaction.shatter'))
assert.ok(cases.manualConduct.derived.some(e => e.type === 'reaction.superconduct'))

if (process.argv.includes('--write')) {
  fs.mkdirSync(new URL('./', destination), {recursive: true})
  // One row per event keeps changes to identities and order legible in diffs.
  const rows = Object.entries(cases).map(([name, trace]) => {
    const fields = Object.entries(trace).map(([key, value]) => {
      const data = Array.isArray(value) && value.length
        ? '[\n      ' + value.map(item => JSON.stringify(item)).join(',\n      ') + '\n    ]'
        : JSON.stringify(value)
      return '    "' + key + '": ' + data
    })
    return '  "' + name + '": {\n' + fields.join(',\n') + '\n  }'
  })
  fs.writeFileSync(destination, '{\n' + rows.join(',\n') + '\n}\n')
} else {
  const expected = JSON.parse(fs.readFileSync(destination, 'utf8'))
  for (const [name, trace] of Object.entries(cases)) {
    const {expectation: score, ...events} = trace
    const {expectation, ...reference} = expected[name]
    assert.deepEqual(events, reference, name + ' event trace')
    assert.ok(Math.abs(score - expectation) <= Math.max(1e-6, 1e-9 * Math.abs(expectation)), name + ' team score')
  }
}
console.table(Object.entries(cases).map(([name, e]) => ({
  name, contacts: e.contacts.length, reactions: e.reactions.length, derived: e.derived.length,
  harmonies: e.harmony.length, expectation: e.expectation,
})))
