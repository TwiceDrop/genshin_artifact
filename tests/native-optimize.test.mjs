import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { nativeSingleOptimize, nativePanelOptimize, optimizeWithBaseline } from '../src/native/optimize.mjs'
import { singleSearchReservedIds } from '../src/algorithms/artifact-ownership.mjs'

const baseline = JSON.parse(readFileSync(new URL('../docs/specs/native-rust-kernel/baseline/search.json', import.meta.url)))
const { input, inventory, targets } = baseline
const target_function = { name: 'MaxATK', params: 'NoConfig', use_dsl: true, dsl_source: targets.repeated }
const artifact_config = { config_obsidian_codex: { set2_rate: 1, set4_rate: 1 } }
const damage = { ...input, artifact_config, target_function, algorithm: 'AStar' }
const panel_search = {
    metric: 'elemental_mastery', direction: 'asc', minArtifactLevel: 12, resultLimit: 2,
    bounds: { recharge: { min: 1.15 }, elemental_mastery: { min: 220, max: 360 } },
}
const panelConfig = {
    character: input.character, weapon: input.weapon, buffs: [], artifact_config,
    constraint: { set_mode: { Set22: ['GladiatorsFinale', 'WanderersTroupe'] } }, panel_search,
}

function host(t, handle) {
    const previous = process.env.VUE_APP_KUUTAR_NATIVE
    process.env.VUE_APP_KUUTAR_NATIVE = '1'
    globalThis.isTauri = true
    globalThis.window = { crypto }
    mockIPC(handle)
    t.after(() => {
        clearMocks()
        delete globalThis.isTauri
        delete globalThis.window
        if (previous === undefined) delete process.env.VUE_APP_KUUTAR_NATIVE
        else process.env.VUE_APP_KUUTAR_NATIVE = previous
    })
}

test('compare the original gear outside the candidate pool using the exact search goal', async t => {
    const original = [inventory[0]]
    const candidates = inventory.slice(1)
    let goal, best
    host(t, (_, {request}) => {
        if (request.operation === 'score') {
            assert.deepEqual(request.input.artifacts, original)
            goal = request.goal
            return {value: 120}
        }
        assert.equal(request.operation, 'search')
        assert.deepEqual(request.goal, goal)
        assert.deepEqual(request.inventory, candidates)
        return {complete:true, original_in_range:true, rows:[{ids:[2,6,12,14,18], value:best}]}
    })
    for (const use_dsl of [false, true]) {
        const config = {...damage, target_function:{...target_function, use_dsl}}
        for (best of [110, 120, 130]) {
            const result = await optimizeWithBaseline(config, candidates, original, {})
            assert.equal(result.keepOriginal, best < 120)
            assert.equal(result.results[0].value, best)
            assert.equal(goal.use_dsl, use_dsl)
        }
    }
})

test('保护另一角色的自定义预设后，原配装中的同一件沙漏不能随更高分的原配装保留', async t => {
    const original = inventory.filter(a => [1,5,9,13,17].includes(a.id))
    const groups = [
        {key:'first', choices:[{key:'role:custom', game:false, ids:[3,7,9,15,19]}]},
        {key:'second', choices:[{key:'current', game:true, ids:original.map(a => a.id)}]},
    ]
    const current = {key:'second', artifactIds:original.map(a => a.id)}
    const originalIds = current.artifactIds
    const byId = new Map(inventory.map(a => [a.id, a]))
    host(t, (_, {request}) => {
        assert.deepEqual(request.input.artifacts, original)
        if (request.operation === 'score') return {value:120}
        if (request.operation === 'panel') return {elemental_mastery:200}
        assert.equal(request.operation, 'search')
        if (request.inventory.some(a => a.id === 9)) {
            return {complete:true, original_in_range:true,
                rows:[{ids:[1,5,9,13,17], value:120}]}
        }
        return {complete:true, original_in_range:true,
            rows:[{ids:[1,5,10,13,17], value:request.goal.kind === 'panel' ? 220 : 110, panel:{elemental_mastery:220}}]}
    })
    const selected = {first:['role:custom'], second:['current']}
    const reservedArtifactIds = singleSearchReservedIds(groups, selected, current, byId)
    const candidates = inventory.filter(a => !reservedArtifactIds.has(a.id))
    for (const config of [damage, panelConfig]) {
        const events = []
        const result = await optimizeWithBaseline(config, candidates, original, {originalIds, reservedArtifactIds, onDebug:e => events.push(e)})
        assert.equal(result.results[0].sand, 10)
        assert.equal(result.keepOriginal, false)
        assert.deepEqual(events.find(e => e.phase === 'baseline-comparison'),
            {phase:'baseline-comparison', originalReserved:true, originalInRange:true, keepOriginal:false})
    }
    const released = singleSearchReservedIds(groups, {second:['current']}, current, byId)
    const result = await optimizeWithBaseline(damage, inventory.filter(a => !released.has(a.id)), original,
        {originalIds, reservedArtifactIds:released})
    assert.equal(result.results[0].sand, 9)
})

test('历史重算用原库存编号判断保护，计算快照的部位序号不参与占用判断', async t => {
    const originalIds = [101, 205, 309, 413, 517]
    const snapshot = inventory.filter(a => [1,5,9,13,17].includes(a.id)).map((a,id) => ({...a,id}))
    host(t, (_, {request}) => {
        assert.deepEqual(request.input.artifacts, snapshot)
        if (request.operation === 'score') return {value:120}
        if (request.operation === 'panel') return {elemental_mastery:200}
        return {complete:true, original_in_range:true,
            rows:[{ids:[1,5,10,13,17], value:request.goal.kind === 'panel' ? 220 : 110, panel:{elemental_mastery:220}}]}
    })
    for (const config of [damage, panelConfig]) {
        for (const [protectedId, keep] of [[309,false],[2,true]]) {
            const candidates = inventory.filter(a => a.id !== protectedId)
            const result = await optimizeWithBaseline(config, candidates, snapshot, {
                originalIds, reservedArtifactIds:new Set([protectedId])
            })
            assert.equal(result.keepOriginal, keep)
        }
    }
})

test('an out-of-range original cannot override the best matching build in either mode', async t => {
    const original = [inventory[0]]
    const bounds = {critical:{min:0.65,max:0.70}}
    host(t, (_, {request}) => {
        if (request.operation === 'score') return {value:120}
        if (request.operation === 'panel') return {critical:0.718}
        assert.deepEqual(request.input.artifacts, original)
        assert.deepEqual(request.roster_bounds, bounds)
        assert.deepEqual(request.constraint, {set_mode:'Any'})
        return {complete:true, original_in_range:false,
            rows:[{ids:[2,6,12,14,18], value:0.686, panel:{critical:0.686}}]}
    })
    const constraint = {set_mode:'Any'}
    for (const config of [
        {...damage, constraint:{...constraint,crit_min:0.65,panel_max:{critical:0.70}}},
        {...panelConfig, constraint, panel_search:{...panel_search,metric:'critical',direction:'desc',bounds}},
    ]) {
        const result = await optimizeWithBaseline(config, inventory, original, {})
        assert.equal(result.keepOriginal, false)
        assert.equal(result.results[0].flower, 2)
    }
})

test('panel comparison follows the selected direction and retains the original panel', async t => {
    const original = inventory.filter(a => [2,6,10,14,18].includes(a.id))
    const panel = {hp:10000, atk:1000, def:700, elemental_mastery:250, recharge:1, critical:0.5, critical_damage:1}
    host(t, (_, {request}) => {
        if (request.operation === 'panel') return panel
        return {complete:true, original_in_range:true, rows:[{ids:[1,5,9,13,17], value:220, panel:{...panel,elemental_mastery:220}}]}
    })
    for (const direction of ['asc','desc']) {
        const config = {...panelConfig, panel_search:{...panel_search, direction}}
        const result = await optimizeWithBaseline(config, inventory, original, {})
        assert.equal(result.keepOriginal, direction === 'desc')
        assert.deepEqual(result.panelBaseline, panel)
    }
})

test('AStarV2 is displayed as AStar and sent as bounded without rewriting the preset', async t => {
    const config = Object.freeze({ ...damage, algorithm: 'AStarV2' })
    host(t, (_, {request}) => {
        assert.equal(request.algorithm, 'bounded')
        return {complete:true, rows:[]}
    })
    await nativeSingleOptimize(config, inventory)
    const {selectedAlgorithm} = await import('../src/native/optimize.mjs')
    assert.equal(selectedAlgorithm(config.algorithm), 'AStar')
    assert.equal(selectedAlgorithm('unknown'), 'unknown')
    assert.equal(config.algorithm, 'AStarV2')
})

test('single search passes the saved target, inventory and constraints to Rust and preserves ranked slots', async t => {
    const filter = { reserved_ids: [11], excluded_owners: ['Amber'], sand_main_stat: ['ATKPercentage'] }
    const constraint = { ...input.constraint, panel_max: { critical: 0.9 } }
    const config = { ...damage, filter, constraint }
    const before = structuredClone({ config, inventory })
    host(t, (command, { request }) => {
        assert.equal(command, 'kuutar_calculate')
        const { character, weapon, buffs, enemy } = input
        assert.deepEqual(JSON.parse(JSON.stringify(request)), {
            operation: 'search', input: { character, weapon, buffs, enemy, artifact_config, artifacts: [] },
            inventory, goal: target_function, filter, constraint: {set_mode:'Any'},
            roster_bounds: {recharge:{min:1},critical:{max:0.9}},
            algorithm: 'bounded', limit: 100, allow_partial: true, verify: false, auto_threads: true,
        })
        return { complete: true, rows: [
            { ids: [2, 6, 12, 14, 18], value: 40 },
            { ids: [1, 7, 10, 15, 17], value: 30 },
        ] }
    })
    assert.deepEqual(await nativeSingleOptimize(config, inventory), [
        { flower: 2, feather: 6, sand: 12, goblet: 14, head: 18, value: 40, ratio: 1 },
        { flower: 1, feather: 7, sand: 10, goblet: 15, head: 17, value: 30, ratio: 0.75 },
    ])
    assert.deepEqual({ config, inventory }, before)
})

test('ordinary searches retain missing slots and teammate effects without changing the saved source', async t => {
    const team_context = [{ source_id: 'preset:ally', preset_name: 'ally', triggers: { recipientOnField: true } }]
    const buff = { name: 'ATKPercentage', config: { ATKPercentage: { p: 25 } }, source_id: 'preset:ally',
        source_character: 'Vesna', source_effect: 'preset:ally:team-attack' }
    const partial = inventory.filter(piece => piece.slot !== 'Flower')
    host(t, (command, { request }) => {
        assert.equal(command, 'kuutar_calculate')
        assert.equal(request.algorithm, 'exhaustive')
        assert.equal(request.auto_threads, true)
        assert.equal(request.allow_partial, true)
        assert.equal(request.input.team_context, undefined)
        assert.deepEqual(JSON.parse(JSON.stringify(request.input.buffs)), [
            { name: buff.name, config: buff.config, source: buff.source_effect },
        ])
        assert.deepEqual(request.inventory, partial)
        return { complete: true, rows: [{ ids: [null, 5, 9, 13, 17], value: -1 }] }
    })
    for (const goal of [
        { ...target_function, use_dsl: false },
        { ...target_function, dsl_source: '// state s = { buffs: [] } @s\nresult = -1' },
    ]) {
        const config = { ...damage, algorithm: 'Naive', target_function: goal, buffs: [buff], team_context }
        const before = structuredClone(config)
        assert.deepEqual(await nativeSingleOptimize(config, partial), [
            { flower: null, feather: 5, sand: 9, goblet: 13, head: 17, value: -1, ratio: null },
        ])
        assert.deepEqual(config, before)
    }
})

test('panel search moves the limit outside the goal and returns only the seven snapshot totals', async t => {
    const panel = { hp: 17100, atk: 1800, def: 891, elemental_mastery: 220, recharge: 1.2, critical: 0.4, critical_damage: 1.1 }
    host(t, (command, { request }) => {
        assert.equal(command, 'kuutar_calculate')
        const { character, weapon, buffs, artifact_config, constraint } = panelConfig
        const { resultLimit, bounds, ...criteria } = panel_search
        assert.deepEqual(JSON.parse(JSON.stringify(request)), {
            operation: 'search', input: { character, weapon, buffs, artifact_config, artifacts: [] },
            inventory, goal: { kind: 'panel', ...criteria }, constraint, roster_bounds:bounds, algorithm: 'bounded', limit: resultLimit, verify: false, auto_threads: true,
        })
        return { complete: true, rows: [
            { ids: [1, 5, 9, 13, 17], value: 220, panel: { ...panel, sources: [], base_atk: 600 } },
            { ids: [1, 5, 10, 13, 17], value: 220, panel },
        ] }
    })
    assert.deepEqual(await nativePanelOptimize(panelConfig, inventory), [
        { flower: 1, feather: 5, sand: 9, goblet: 13, head: 17, panel, value: 220 },
        { flower: 1, feather: 5, sand: 10, goblet: 13, head: 17, panel, value: 220 },
    ])
})

test('cancellation discards partial rows, a concurrent success and late progress', async t => {
    let active, finish
    const events = [], progress = [], cancellations = []
    host(t, (command, job) => {
        if (command === 'kuutar_cancel') {
            cancellations.push(job.id)
            return { found: true }
        }
        active = job
        return new Promise(resolve => { finish = resolve })
    })
    const options = { onDebug: e => events.push(e), onProgress: p => progress.push(p) }
    await assert.rejects(nativeSingleOptimize(damage, inventory, { ...options, signal: AbortSignal.abort() }),
        { name: 'AbortError', message: '计算已取消' })
    assert.equal(active, undefined)
    for (const cancelled of [true, false]) {
        const controller = new AbortController()
        const job = nativePanelOptimize(panelConfig, inventory, { ...options, signal: controller.signal })
        await Promise.resolve()
        const { id, progress: channel } = active
        const count = progress.length
        if (!cancelled) controller.abort()
        finish({ complete: !cancelled, cancelled, rows: [{ ids: [1, 5, 9, 13, 17], value: 7 }] })
        await assert.rejects(job, { name: 'AbortError', message: '计算已取消' })
        if (!cancelled) assert.deepEqual(cancellations, [id])
        channel.onmessage({ id, progress: { candidates: 10, covered: 10, complete: true } })
        assert.equal(progress.length, count)
        assert.equal(events.at(-1).phase, 'cancelled')
    }
})

test('progress counts pruned builds as covered and reports completion once, after the result arrives', async t => {
    let now = 0
    t.mock.method(performance, 'now', () => now)
    const progress = [], events = []
    const part = { candidates: 40, covered: 10, evaluated: 6, matched: 3, pruned_by_set: 1,
        pruned_by_stats: 2, pruned_by_rank: 1, complete: false, cancelled: false, timed_out: false }
    const end = { ...part, covered: 40, evaluated: 36, matched: 18, complete: true }
    host(t, (command, { id, progress: channel }) => {
        now = 1000
        channel.onmessage({ id, progress: part })
        now = 4000
        channel.onmessage({ id, progress: end })
        return { ...end, matched_is_exact: false, rechecked: 1, rows: [{ ids: [1, 5, 9, 13, 17], value: 0 }] }
    })
    const rows = await nativeSingleOptimize(damage, inventory, {
        onProgress: p => progress.push(p), onDebug: e => events.push(e),
    })
    assert.deepEqual(progress.map(p => [p.candidateSpace, p.evaluated, p.remainingGroups, p.percent, p.etaMs]), [
        [40, 6, 30, 25, 3000], [40, 36, 0, 100, 0],
    ])
    assert.equal(progress[1].matchedIsExact, false)
    assert.equal(progress[1].prunedByRank, 1)
    assert.equal(progress[1].retained, 1)
    assert.equal(rows[0].ratio, null)
    assert.equal(events[0].phase, 'optimization-started')
    assert.equal(events.at(-1).phase, 'completed')
    assert.equal(events.at(-1).resultCount, 1)
})

test('Rust errors keep their stage, field and reason in Debug and never start a Worker', async t => {
    const detail = { stage: 'dsl', field: 'source[3:7]', reason: 'unknown name' }
    const events = []
    host(t, () => { throw detail })
    await assert.rejects(nativeSingleOptimize(damage, inventory, {
        onDebug(event) {
            events.push(event)
            if (event.phase === 'optimization-started') throw Error('broken diagnostic listener')
        },
    }), { ...detail, message: '配装计算失败：[dsl] source[3:7] unknown name' })
    const { error } = events.find(e => e.phase === 'native-error')
    assert.equal(error.stage, 'dsl')
    assert.equal(error.field, 'source[3:7]')
    assert.equal(error.reason, 'unknown name')
    assert.match(error.stack, /unknown name/)
    assert.equal(events.at(-1).phase, 'failed')
    delete globalThis.isTauri
    await assert.rejects(nativePanelOptimize(panelConfig, inventory), { stage: 'ipc', field: 'platform' })
})

test('only a complete Rust result can be recorded as a successful search', async t => {
    const responses = [
        { complete: false, timed_out: true, rows: [{ ids: [1, 5, 9, 13, 17], value: 7 }] },
        { complete: true, rows: null },
    ]
    host(t, () => responses.shift())
    for (const field of ['timed_out', 'rows']) {
        const events = []
        await assert.rejects(nativeSingleOptimize(damage, inventory, { onDebug: e => events.push(e) }),
            { stage: 'search', field })
        assert.equal(events.at(-1).phase, 'failed')
    }
})

test('the release default uses the same native entry for damage and panel searches', async t => {
    const goals = []
    host(t, (command, {request}) => {
        assert.equal(command, 'kuutar_calculate')
        goals.push(request.goal)
        return {complete:true, rows:[]}
    })
    delete process.env.VUE_APP_KUUTAR_NATIVE
    assert.deepEqual(await nativeSingleOptimize(damage, inventory), [])
    assert.deepEqual(await nativePanelOptimize(panelConfig, inventory), [])
    assert.equal(goals[0].use_dsl, true)
    assert.equal(goals[1].kind, 'panel')
})

test('native Cyno opens the enhanced stellar bolt and keeps the previous combo selectable', async t => {
    let goal
    host(t, (command, { request }) => {
        assert.equal(command, 'kuutar_calculate')
        assert.deepEqual(request.goal, goal)
        return { complete: true, candidates: 0, covered: 0, rows: [] }
    })
    const { targetFunctionByCharacterName } = await import('../src/assets/target_function.js?cyno-native')
    const [first, saved] = targetFunctionByCharacterName.Cyno
    assert.equal(first.name, 'CynoStellarConduct')
    assert.deepEqual(first.config, [])
    assert.equal(saved.name, 'CynoDefault')
    assert(saved.config.some(c => c.name === 'aggravate_rate'))
    goal = { name: first.name, params: 'NoConfig', use_dsl: false, dsl_source: '' }
    await nativeSingleOptimize({ ...damage, character: { ...input.character, name: 'Cyno' }, target_function: goal }, [])
})

test('the release default preserves the saved Cyno combo alongside the new goal', async t => {
    const previous = process.env.VUE_APP_KUUTAR_NATIVE
    delete process.env.VUE_APP_KUUTAR_NATIVE
    t.after(() => { if (previous !== undefined) process.env.VUE_APP_KUUTAR_NATIVE = previous })
    const { targetFunctionByCharacterName } = await import('../src/assets/target_function.js?cyno-release')
    assert.deepEqual(targetFunctionByCharacterName.Cyno.map(t => t.name), ['CynoStellarConduct','CynoDefault'])
})
