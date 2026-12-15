// Exercise the two actual page entry points. Only the WebView IPC boundary is mocked.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { mockIPC } from '@tauri-apps/api/mocks'
import { ref } from 'vue'
import { wasmSingleOptimize } from '../../src/wasm/single_optimize.js'
import { wasmPanelOptimize } from '../../src/wasm/panel_optimize.js'
import { buildIds } from '../../src/algorithms/calculation-history.mjs'
import { singleCalculatorInputs } from '../../tests/helpers/single-calculator-inputs.mjs'
import { PANEL_STATS, newPanelSearchOptions, optimizePanel } from '../../beta-data/panel-search.mjs'
import { fixture, optimizer } from '../interface-audit-7108.mjs'
import { api } from '../runtime.mjs'
import { nativeBatch } from '../native-stream.mjs'

const exe = process.argv[2]
assert.ok(exe, 'Usage: node beta-tools/native-optimization/compare.mjs <kuutar_core executable>')
const baseline = name => JSON.parse(readFileSync(new URL(
    '../../docs/specs/native-rust-kernel/baseline/' + name + '.json', import.meta.url)))
const search = baseline('search'), single = baseline('single')
const dsl = dsl_source => ({ name: 'MaxATK', params: 'NoConfig', use_dsl: true, dsl_source })
const close = (actual, expected) => assert.ok(Math.abs(actual - expected) <= 1e-8 * Math.max(1, Math.abs(expected)),
    actual + ' differs from ' + expected)

process.env.VUE_APP_KUUTAR_NATIVE = '1'
globalThis.isTauri = true
globalThis.window = { crypto }
let searches = 0, rechecked = 0
mockIPC((command, { request }) => {
    assert.equal(command, 'kuutar_calculate')
    assert.equal(request.operation, 'search')
    const [report] = nativeBatch(exe, [request])
    if (report.error) throw report.error
    assert.equal(report.rechecked, report.rows.length)
    searches++
    rechecked += report.rechecked
    return report
})

async function run(config, inventory) {
    const execute = config.panel_search ? wasmPanelOptimize : wasmSingleOptimize
    const progress = [], events = []
    const rows = await execute(config, inventory, { onProgress: p => progress.push(p), onDebug: e => events.push(e) })
    const last = progress.at(-1)
    if (config.panel_search) assert.equal(progress[0].searchStage, 'panelCompile')
    assert.equal(last.percent, 100)
    assert.equal(last.remainingGroups, 0)
    assert.equal(last.retained, rows.length)
    assert.equal(last.candidateSpace, last.evaluated + last.prunedBySet + last.prunedByStats + last.prunedByRank)
    assert.equal(events.at(-1).phase, 'completed')
    return rows
}

// The saved baseline was independently enumerated using the public damage API.
const expected = new Map(search.top.map(([value, ...ids]) => [ids.join(','), value]))
for (const [name, source] of Object.entries(search.targets)) {
    const config = { ...search.input, target_function: dsl(source), algorithm: 'AStar' }
    const rows = await run(config, search.inventory)
    assert.deepEqual(rows, await run({ ...config, algorithm: 'Naive' }, search.inventory))
    assert.equal(rows.length, 100)
    assert.deepEqual(new Set(rows.map(row => buildIds(row).join(','))), new Set(expected.keys()))
    const changedRanks = []
    let maxDelta = 0
    for (const [index, row] of rows.entries()) {
        const key = buildIds(row).join(','), reference = expected.get(key)
        close(row.value, reference)
        close(row.value, search.top[index][0])
        close(row.ratio, reference / search.top[0][0])
        maxDelta = Math.max(maxDelta, Math.abs(row.value - reference))
        if (key !== search.top[index].slice(1).join(',')) changedRanks.push(index + 1)
    }
    console.log({ name, maxDelta, changedRanks, best: buildIds(rows[0]) })
}

const character = fixture('Kaeya', 'MaxATK')
const named = optimizer(character)
for (const inventory of [character.artifacts, character.artifacts.slice(1), character.artifacts.slice(0, 1)]) {
    const [old] = api.OptimizeSingleWasm.optimize(named, inventory)
    for (const algorithm of ['Naive', 'AStar']) {
        const rows = await run({ ...named, algorithm }, inventory)
        assert.equal(rows.length, 1)
        assert.deepEqual(buildIds(rows[0]), buildIds(old).map(id => id ?? null))
        close(rows[0].value, old.value)
    }
}

const { input, source, state_source } = single.cases.citlali
const { inventory } = single

// An actual configured character target, two required sets and two possible sands.
const split = inventory.map(piece => piece.id <= 2 ? { ...piece, set_name: 'WanderersTroupe' } : piece)
const kaeya = optimizer(fixture('Kaeya', 'KaeyaDefault'))
const pair = { ...kaeya, target_function: { ...kaeya.target_function, params: { KaeyaDefault: { melt_rate: 0.5 } } },
    constraint: { set_mode: { Set22: ['GladiatorsFinale', 'WanderersTroupe'] } } }
// The published batch may omit an eligible runner-up. Score each complete set independently.
const oldPair = single.builds.map(ids =>
    api.OptimizeSingleWasm.optimize(pair, ids.map(id => split.find(piece => piece.id === id)))[0])
    .sort((a, b) => b.value - a.value)
const newPair = await run(pair, split)
assert.equal(newPair.length, 2)
assert.deepEqual(newPair.map(buildIds), oldPair.map(buildIds))
for (const [i, row] of newPair.entries()) close(row.value, oldPair[i].value)
assert.deepEqual(await run({ ...pair, algorithm: 'AStar' }, split), newPair)
for (const algorithm of ['Naive', 'AStar']) {
    const lengths = new Set(Array.from({ length: 12 }, () =>
        api.OptimizeSingleWasm.optimize({ ...pair, algorithm }, split).length))
    console.log({ algorithm, legacyPairCounts: [...lengths], individual: oldPair.map(r => [r.sand, r.value]) })
}
assert.deepEqual(await run({ ...pair, algorithm: 'AStar',
    constraint: { set_mode: { Set22: ['GladiatorsFinale', 'GladiatorsFinale'] } } }, split), [])

const amber = single.cases.amber
for (const { override, expectation } of Object.values(amber.variations)) {
    const rows = await run({ ...amber.input, ...override, target_function: dsl(amber.source),
        algorithm: 'AStar', constraint: { set_mode: 'Any' } }, inventory)
    assert.deepEqual(rows.map(r => r.sand), [3, 6])
    for (const [index, row] of rows.entries()) close(row.value, expectation[index])
}

const buffs = [{ name: 'NahidaTalent1', config: { NahidaTalent1: { max_em: 900 } },
    source_id: 'preset:ally', source_character: 'Nahida', source_effect: 'preset:ally:NahidaTalent1' }]
const base = { ...input, buffs, constraint: { set_mode: { Set4: 'GladiatorsFinale' } } }
const damage = { ...base, target_function: dsl(state_source), algorithm: 'AStar' }
const panel = { ...base, panel_search: { ...newPanelSearchOptions(), metric: 'elemental_mastery', direction: 'asc',
    bounds: { elemental_mastery: { min: 340, max: 527 } } } }

// Run the Vue page's actual input builders, including preset restoration and set configuration.
const mode = ref('auto')
const codex = inventory.map(item => ({ ...item, set_name: 'ObsidianCodex' }))
const controls = singleCalculatorInputs({
    ...damage, constraint: { set_mode: { Set4: 'ObsidianCodex' } },
    team_context: [{ source_id: 'preset:ally', preset_name: 'ally', triggers: {} }],
}, [], ref({ config_obsidian_codex: { set2_rate: 0, set4_rate: 0 } }), mode)
for (const [setting, expectedCrit] of [['auto', 0.761], ['custom', 0.361]]) {
    mode.value = setting
    const query = controls.optimize()
    const builds = await run(query, codex)
    assert.deepEqual(builds.map(r => r.sand), [6, 3])
    const panelQuery = { ...controls.panel(), constraint: query.constraint,
        panel_search: { ...newPanelSearchOptions(), metric: 'critical' } }
    const totals = await run(panelQuery, codex)
    assert.equal(totals.length, 2)
    for (const row of totals) close(row.value, expectedCrit)
}

const partial = inventory.slice(1)
assert.equal((await run({ ...damage, target_function: dsl(source) }, partial)).length, 2)
assert.deepEqual(await run(damage, partial), [])
assert.deepEqual(await run(panel, partial), [])

// Damage eligibility uses convertible mastery. Panel bounds use total mastery.
for (const max of [526, 527]) {
    const constraint = { ...base.constraint, em_min: 300, panel_max: { elemental_mastery: max } }
    assert.deepEqual((await run({ ...damage, constraint }, inventory)).map(r => r.sand), max === 527 ? [6] : [])
}
assert.deepEqual((await run(panel, inventory)).map(r => [r.sand, r.value]), [[3, 340], [6, 527]])
const tied = [...inventory, { ...inventory[2], id: 0 }].reverse()
for (const { key: metric } of PANEL_STATS) {
    for (const direction of ['asc', 'desc']) {
        const config = { ...panel, panel_search: { ...panel.panel_search, metric, direction, resultLimit: 2 } }
        const reference = optimizePanel(api, config, tied)
        const rows = await run(config, tied)
        assert.deepEqual(rows.map(buildIds), reference.map(buildIds))
        assert.equal(rows.length, 2)
        for (const [i, row] of rows.entries()) {
            close(row.value, reference[i].value)
            for (const { key } of PANEL_STATS) close(row.panel[key], reference[i].panel[key])
        }
    }
}

const filter = { sand_main_stat: ['ElementalMastery'], exclude_equipped: true, reserved_ids: [8], excluded_ids: [9] }
const candidates = [
    ...inventory.slice(0, 5), { ...inventory[5], owner: 'Citlali' },
    ...[{ owner: 'Amber' }, {}, {}, { omit: true }, { level: 15 }].map((meta, i) => ({ ...inventory[5], id: 7 + i, ...meta })),
]
assert.deepEqual((await run({ ...panel, filter }, candidates)).map(r => r.sand), [6])
const signed = await run({ ...damage, target_function: dsl('state bare = { buffs: [] }\nprop m = Citlali.em @bare\nresult = 115-m') }, inventory)
assert.deepEqual(signed.map(r => [r.sand, r.value, r.ratio]), [[3, 0, null], [6, -187, null]])
for (const value of [0, -1]) {
    const rows = await run({ ...damage, target_function: dsl('result = ' + value) }, inventory)
    assert.deepEqual(rows.map(r => [r.sand, r.value, r.ratio]), [[3, value, null], [6, value, null]])
}
await assert.rejects(run({ ...damage, target_function: dsl('result = unknown_name') }, inventory),
    error => error.stage === 'dsl' && !!error.field && !!error.reason)
console.log({ searches, rechecked, panelRankings: PANEL_STATS.length * 2, invalidDslRejected: true })
