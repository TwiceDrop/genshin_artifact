// Run the public adapter through a simulated Tauri transport backed by the
// actual Rust CLI. Only this test process opens the archived 7.3 runtime.
import assert from 'node:assert/strict'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { nativeBatch } from '../native-stream.mjs'
import { nativeSingleTeamContext } from '../../src/native/support.mjs'
import { nativeInput } from '../../src/native/input.mjs'
import { cases } from './cases.mjs'
import { checkTargets } from './targets.mjs'
import { api, deriveSingleTeamContext, gear, readPanel, singleSearchArtifactConfig } from './reference.mjs'

const executable = process.argv[2]
const rows = [...cases()]
const before = structuredClone(rows)
const args = ({ recipient, selected, presets, inventory }) => [recipient, selected, presets, id => inventory.get(id), a => a]

function reference(row) {
    const context = deriveSingleTeamContext(api, ...args(row))
    const { artifactConfig, artifactEffectMode } = row.options
    const effectiveArtifactConfig = artifactEffectMode === 'auto'
        ? singleSearchArtifactConfig(artifactConfig, row.recipient.character.name, context.buffs, context.sources)
        : artifactConfig
    return { ...context, effectiveArtifactConfig }
}

async function native() {
    const pending = []
    globalThis.isTauri = true
    globalThis.window = { crypto }
    mockIPC((command, { request }) => new Promise((resolve, reject) => {
        assert.equal(command, 'kuutar_calculate')
        pending.push({ request, resolve, reject })
        if (pending.length !== rows.length) return
        const replies = nativeBatch(executable, pending.map(job => job.request))
        for (const [i, reply] of replies.entries()) {
            if (reply.error) pending[i].reject(reply.error)
            else pending[i].resolve(reply)
        }
    }))
    try {
        return await Promise.all(rows.map(row => nativeSingleTeamContext(...args(row), row.options)))
    } finally {
        clearMocks()
        delete globalThis.isTauri
        delete globalThis.window
    }
}

let largest = 0
const failures = []
function compare(actual, expected, label) {
    if (typeof expected === 'number') {
        const delta = Math.abs(expected - actual)
        if (typeof actual !== 'number' || !(delta <= Math.max(1, Math.abs(expected)) * 1e-8)) {
            failures.push(label + ': ' + actual + ' vs ' + expected)
        } else largest = Math.max(largest, delta)
    } else if (expected && typeof expected === 'object') {
        if (!actual || typeof actual !== 'object' || Array.isArray(actual) !== Array.isArray(expected) ||
            Object.keys(actual).sort().join() !== Object.keys(expected).sort().join()) {
            failures.push(label + ': ' + JSON.stringify(actual)?.slice(0, 190) + ' vs ' + JSON.stringify(expected)?.slice(0, 190))
        } else {
            for (const key of Object.keys(expected)) compare(actual[key], expected[key], label + '.' + key)
        }
    } else if (actual !== expected) failures.push(label + ': ' + actual + ' vs ' + expected)
}

// The corrected Qiqi C2 is documented in baseline/branches.md. Keep the
// original observation, require its exact old contribution and use the two
// independent base-ATK fields to predict the change in the exported C6 buff.
function corrected(row, observation) {
    const buff = observation.automatic.find(b => b.name === 'QiqiC6StellarConduct')
    if (!buff) return observation
    const entry = row.selected.find(s => s.sourceId === buff.source_id)
    const { character, weapon, artifactIds, artifactEffectMode, artifactConfig, buffs } = row.presets[entry.presetName].item
    if (!character.params.Qiqi.stellar_conduct_state) return observation
    const { atk } = api.CommonInterface.get_attribute({
        character, weapon, artifacts: artifactIds.map(id => row.inventory.get(id)),
        artifact_config: artifactEffectMode === 'custom' ? artifactConfig : null,
        buffs: buffs.filter(b => !b.lock),
    })
    assert.equal(atk['二命：冰寒蚀骨（辉映·星超导）'], 0.5, row.label)
    const copy = structuredClone(observation)
    const effect = copy.automatic.find(b => b.name === 'QiqiC6StellarConduct')
    assert.ok(copy.buffs.includes(effect))
    effect.config.QiqiC6StellarConduct.atk += (atk['角色基础攻击'] + atk['武器基础攻击']) / 2 - 0.5
    return copy
}

const released = rows.map(reference)
const references = rows.map((row, i) => corrected(row, released[i]))
const qiqiCorrections = references.filter((ref, i) => ref !== released[i]).length
assert.deepEqual(rows, before)
const current = await native()
assert.deepEqual(rows, before)
const counts = {}
for (const [i, row] of rows.entries()) {
    const category = row.label.split(' ')[0]
    counts[category] = (counts[category] || 0) + 1
    compare(current[i], references[i], row.label)
    if (['invalid','nightweaver'].includes(category)) assert.ok(released[i].issues.length, row.label)
    else if (released[i].issues.length) failures.push(row.label + ' could not produce a reference ' + released[i].issues.join(' '))
}

// Break a four-piece Gilded Dreams bonus by switching the sands. Each search
// must use the same donor stats, but recalculate the wearer's set and rolls.
const original = gear.map((a, i) => ({ ...a, id: a.id + 100, set_name: i < 4 ? 'GildedDreams' : 'GladiatorsFinale' }))
const other = { ...original[2], id: 108, set_name: 'WanderersTroupe', main_stat: ['ElementalMastery', 187] }
const alternate = original.map((piece, i) => i === 2 ? other : piece)
const requests = [], expected = [], targets = []
const withTeam = (row, context) => ({
    character: row.recipient.character, weapon: row.recipient.weapon, artifacts: [],
    buffs: context.buffs, artifact_config: context.effectiveArtifactConfig,
})
for (const [i, row] of rows.entries()) {
    if (!row.consume || current[i].issues.length || released[i].issues.length) continue
    const input = nativeInput(withTeam(row, current[i]))
    const reference = withTeam(row, references[i])
    targets.push({ label: row.label, input, reference })
    const builds = [original, alternate].map(items => ({
        panel: readPanel(api, reference, items),
        ids: items.map(piece => piece.id),
    }))
    requests.push({ operation: 'panel', input: { ...input, artifacts: original } })
    expected.push({ label: row.label + ' panel', panel: builds[0].panel })
    requests.push({
        operation: 'search', input, inventory: [...original, other], limit: 2, verify: true,
        goal: { kind: 'panel', metric: 'atk', direction: 'desc', minArtifactLevel: 1, bounds: {} },
    })
    expected.push({ label: row.label + ' search', builds: builds.sort((a, b) => b.panel.atk - a.panel.atk) })
}
function checkPanel(panel, reference, label) {
    for (const [key, value] of Object.entries(reference)) compare(panel?.[key], value, label + '.' + key)
}
for (const [i, reply] of nativeBatch(executable, requests).entries()) {
    const { label, panel, builds } = expected[i]
    if (reply.error) failures.push(label + ' ' + JSON.stringify(reply.error))
    else if (panel) checkPanel(reply, panel, label)
    else {
        compare(reply.complete, true, label + '.complete')
        compare(reply.rows?.length, 2, label + '.count')
        for (const [j, build] of builds.entries()) {
            compare(reply.rows?.[j]?.ids, build.ids, label + '.ids[' + j + ']')
            compare(reply.rows?.[j]?.value, build.panel.atk, label + '.value[' + j + ']')
            checkPanel(reply.rows?.[j]?.panel, build.panel, label + '.build[' + j + ']')
        }
    }
}
checkTargets(executable, targets, original, alternate, other, compare)
console.log({ contexts: rows.length, counts, qiqiCorrections, fiveEntries: targets.length, maxAbsoluteDifference: largest, differences: failures.length })
if (failures.length) {
    console.error(failures.slice(0, 24).join('\n'))
    process.exitCode = 1
}
