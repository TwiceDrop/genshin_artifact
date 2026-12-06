import assert from 'node:assert/strict'
import test from 'node:test'
import { analyzeArtifactSubstats, artifactLevelCaps, artifactRollValue, changeArtifactRoll }
    from '../src/algorithms/artifact-substat-rolls.mjs'

const row = (key, value) => ({ key, value })
const analyze = (star, level, rows) => analyzeArtifactSubstats(star, level, 'HPFixed', rows)

test('add and remove one exact tier before rounding the displayed value', () => {
    assert.equal(artifactRollValue(5, 'CriticalRate', [0, 0, 1]), .086)
    const increased = changeArtifactRoll(5, 'CriticalRate', [[0, 0, 1]], 3, 1, 4)
    assert.deepEqual(increased, [{ value: .124, histories: [[0, 0, 1, 3]] }])
    assert.deepEqual(changeArtifactRoll(5, 'CriticalRate', increased[0].histories, 1, -1, 4),
        [{ value: .093, histories: [[0, 0, 3]] }])
    assert.deepEqual(changeArtifactRoll(5, 'CriticalRate', [[0, 0, 1]], 2, -1, 4), [])
    assert.deepEqual(changeArtifactRoll(5, 'CriticalRate', [[0, 0, 1]], 3, 1, 3), [])
    assert.equal(artifactRollValue(5, 'ATKFixed', [0, 0]), 27)
})

test('manual totals keep every count supported by a complete legal artifact', () => {
    const rows = [row('CriticalRate', .163), row('CriticalDamage', .078), row('ElementalMastery', 23), row('DEFFixed', 19)]
    const both = analyze(5, 20, rows)
    assert.equal(both.valid, true)
    assert.deepEqual(both.totalRange, [8, 9])
    assert.deepEqual(new Set(both.candidates[0].map(history => history.length)), new Set([5, 6]))

    rows[3] = row('DEFFixed', 37)
    const nine = analyze(5, 20, rows)
    assert.equal(nine.valid, true)
    assert.deepEqual(nine.totalRange, [9, 9])
    assert.deepEqual(new Set(nine.candidates[0].map(history => history.length)), new Set([5]))
})

test('adding a tier to an ambiguous manual total exposes distinct resulting values', () => {
    const source = analyze(5, 20, [row('CriticalRate', .156)]).candidates[0]
    const outcomes = changeArtifactRoll(5, 'CriticalRate', source, 3, 1, 6)
    assert.deepEqual(outcomes.map(outcome => outcome.value), [.194, .195])
})

test('reject duplicate, same-main, impossible and out-of-budget manual values', () => {
    const rows = [row('CriticalRate', .117), row('CriticalDamage', .233), row('ElementalMastery', 23), row('DEFFixed', 19)]
    assert.equal(analyze(5, 20, rows).valid, true)
    assert.equal(analyze(5, 12, rows).valid, false)
    assert.equal(analyze(5, 20, [...rows.slice(0, 3), row('CriticalRate', .039)]).conflict, true)
    assert.equal(analyze(5, 20, [...rows.slice(0, 3), row('HPFixed', 299)]).conflict, true)
    assert.deepEqual(analyze(5, 20, [...rows.slice(0, 3), row('DEFFixed', 19.1)]).invalidRows, [3])
    assert.equal(analyze(5, 20, [...rows.slice(0, 2), row('ElementalMastery', 23.31), rows[3]]).valid, true)
})

test('upgrades unlock new lines before an existing line can be reinforced', () => {
    const initial = [row('CriticalRate', .039), row('CriticalDamage', .078), row('ElementalMastery', 23), null]
    assert.equal(analyze(5, 0, initial).valid, true)
    assert.equal(analyze(5, 4, initial).valid, false)
    assert.equal(analyze(5, 4, [row('CriticalRate', .078), ...initial.slice(1)]).valid, false)
    assert.equal(analyze(5, 4, [...initial.slice(0, 3), row('DEFFixed', 19)]).valid, true)
    assert.equal(analyze(1, 0, [null, null, null, null]).valid, true)
    assert.equal(analyze(2, 4, [row('ATKFixed', 5), null, null, null]).valid, true)
    assert.equal(artifactLevelCaps[2], 4)
})

test('reserve one roll for each missing line and distinguish missing lines from full budgets', () => {
    const crit = row('CriticalRate', .233)
    const draft = analyze(5, 20, [crit, null, null, null])
    assert.deepEqual(draft.additionLimits, [6, 1, 1, 1])

    const threeRolls = { key: 'CriticalDamage', value: .233, histories: [[3, 3, 3]] }
    const incomplete = analyze(5, 20, [crit, threeRolls, null, null])
    assert.deepEqual(incomplete.totalRange, [9, 9])
    assert.equal(incomplete.lineCount, 2)
    assert.deepEqual(incomplete.lineRange, [4, 4])
    assert.equal(incomplete.valid, false)
})
