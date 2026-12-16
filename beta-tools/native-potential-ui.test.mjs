import test from 'node:test'
import assert from 'node:assert/strict'
import { setImmediate as tick } from 'node:timers/promises'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { ref, effectScope } from 'vue'
import { rankingContext, scoreBuild } from '../src/algorithms/artifact-score/score.mjs'
import { useMarksInventory, useMarksBuild, equippedMarksDetails } from '../src/native/use-marks.mjs'
import { nativePotential, nativeArtifactRank, nativeTheoreticalSet } from '../src/native/artifacts.mjs'
import { createNativeMarks } from '../src/native/marks.mjs'

const flower = { id: 9, position: 'flower', mainTag: { name: 'lifeStatic', value: 4780 },
    normalTags: [{ name: 'critical', value: .039 }] }
const feather = { ...flower, id: 2, position: 'feather', mainTag: { name: 'attackStatic', value: 311 } }

function mock(t, calculate, cancel) {
    const previous = process.env.VUE_APP_KUUTAR_NATIVE
    process.env.VUE_APP_KUUTAR_NATIVE = '1'
    globalThis.isTauri = true
    globalThis.window = { crypto }
    mockIPC((command, {request, id}) => {
        if (command === 'kuutar_cancel' && cancel) return cancel(id)
        assert.equal(command, 'kuutar_calculate')
        return calculate(request, id)
    })
    const scope = effectScope()
    t.after(() => {
        scope.stop()
        clearMocks()
        delete globalThis.isTauri
        delete globalThis.window
        if (previous === undefined) delete process.env.VUE_APP_KUUTAR_NATIVE
        else process.env.VUE_APP_KUUTAR_NATIVE = previous
    })
    return scope
}

test('inventory uses one batch per profile and discards out-of-order results', async t => {
    const pending = [], ids = [], cancelled = []
    const scope = mock(t, ({operation, query}, id) => {
        ids.push(id)
        assert.equal(operation, 'artifact_marks')
        assert.equal(query.kind, 'inventory')
        assert.equal(query.entries.length, 2)
        return new Promise(resolve => pending.push(resolve))
    }, id => cancelled.push(id))
    const items = ref([flower, feather])
    const context = ref(rankingContext('甘雨'))
    const rows = scope.run(() => useMarksInventory(items, context))
    await tick()
    context.value = rankingContext('薇斯纳·星扩散')
    await tick()
    assert.equal(pending.length, 2)
    assert.deepEqual(cancelled, [ids[0]])
    pending[1]([{index: 1, score: 14, grade: 'B'}, {index: 0, score: 7, grade: 'C'}])
    await tick()
    pending[0]([{index: 0, score: 35, grade: 'SS'}, {index: 1, score: 21, grade: 'A'}])
    await tick()
    assert.deepEqual(rows.value.map(({item, grade}) => [item.id, grade]), [[2, 'B'], [9, 'C']])
    context.value = null
    await tick()
    assert.deepEqual(rows.value.map(({item, score}) => [item.id, score]), [[9, null], [2, null]])
    assert.equal(pending.length, 2)
    assert.deepEqual(cancelled, [ids[0]])
    context.value = rankingContext('甘雨')
    await tick()
    scope.stop()
    await tick()
    assert.deepEqual(cancelled, [ids[0], ids[2]])
    pending[2]([{index: 0, score: 30, grade: 'S'}, {index: 1, score: 9, grade: 'B'}])
    await tick()
    assert.deepEqual(rows.value.map(({item, score}) => [item.id, score]), [[9, null], [2, null]])
})

test('equipped hover reuses the same build and active profile as the total', async t => {
    let count = 0
    const scope = mock(t, ({query}) => {
        count++
        assert.deepEqual(query.items[0].subs, [['cpct', 3.9]])
        assert.equal(query.profile.weights.mastery, 75)
        return { artifacts: [{pos: 0, score: 7, grade: 'C', main: 0, subs: [7]}],
            count: 1, complete: false, total: 7, grade: null, average: 1.4 }
    })
    const items = ref([flower, null])
    const context = ref(rankingContext('薇斯纳·星扩散'))
    const build = scope.run(() => useMarksBuild(items, context))
    await tick()
    assert.equal(build.value.grade, scoreBuild(items.value, context.value).grade)
    const details = equippedMarksDetails(build.value, flower, context.value, items.value)
    assert.equal(details.score, build.value.total)
    assert.deepEqual(details.subs, [{...flower.normalTags[0], score: 7}])
    assert.equal(count, 1)
})

test('in-flight marks remain attached to the submitted item order and substats', async () => {
    const items = structuredClone([flower, feather])
    const context = rankingContext('甘雨')
    const marks = createNativeMarks(async ({ query }) => {
        await tick()
        if (query.kind === 'inventory') return [{index: 1, score: 7, grade: 'C'}]
        return { artifacts: query.items.map(({pos}) => ({pos, score: 7, subs: [7]})) }
    })
    const build = marks.build(items, context)
    const one = marks.details(items[0], context, items)
    const ranking = marks.inventory(items, context)
    items[0].normalTags[0] = {name: 'criticalDamage', value: .078}
    items.reverse()
    const expected = [{...flower.normalTags[0], score: 7}]
    assert.deepEqual((await build).artifacts[0].subs, expected)
    assert.deepEqual((await one).subs, expected)
    assert.equal((await ranking)[0].item.id, feather.id)
})

test('potential, target rank and theoretical wrappers preserve arguments and cancellation', async t => {
    const calls = []
    mock(t, request => {
        calls.push(request)
        return request.operation === 'theoretical_set' ? { cancelled: request.seed === 2, results: [request.seed] } : []
    })
    const input = { character: {name: 'Kaeya'}, weapon: {name: 'DullBlade'}, artifacts: [], buffs: [] }
    const pf = { name: 'ArtifactEff', config: 'NoConfig' }
    const goal = { name: 'MaxATK', params: 'NoConfig' }
    await nativePotential([], pf)
    await nativeArtifactRank(input.character, input.weapon, goal, [])
    assert.deepEqual(await nativeTheoreticalSet(input, goal, {seed: 1}), [1])
    await assert.rejects(nativeTheoreticalSet(input, goal, {seed: 2}), {name: 'AbortError'})
    assert.deepEqual(JSON.parse(JSON.stringify(calls)), [{operation: 'potential', inventory: [], pf},
        {operation: 'artifact_rank', input, goal, inventory: []},
        {operation: 'theoretical_set', input, goal, seed: 1},
        {operation: 'theoretical_set', input, goal, seed: 2}])
})
