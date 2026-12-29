import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import * as vue from 'vue'
import characters from '../src/assets/_gen_character.js'
import * as simple from '../src/algorithms/simple-calculation.mjs'
import * as history from '../src/algorithms/calculation-history.mjs'
import * as ownership from '../src/algorithms/artifact-ownership.mjs'
import * as optimize from '../src/native/optimize.mjs'
import * as single from '../src/native/single.mjs'
import { loadSimpleCalculator } from './helpers/simple-calculator.mjs'

const { inventory, input } = JSON.parse(readFileSync(new URL('../docs/specs/native-rust-kernel/baseline/search.json', import.meta.url)))

test('简化模式仅从合规库存选最优，原穿戴仍可作比较，锁定与编辑候选后旧结果失效', async t => {
    const worn = [1, 5, 9, 13, 17], companion = [3, 7, 11, 15, 19]
    const stock = vue.ref(new Map(inventory.filter(a => worn.includes(a.id) || companion.includes(a.id) || a.id === 18)
        .map(a => [a.id, { ...a, contentHash: 'initial', omit: false }])))
    const presets = {
        target: {item: { ...input, artifactIds: worn }},
        teammate: {item: { ...input, character: { ...input.character, name: 'Zhongli' }, artifactIds: companion }},
    }
    let saved
    const useSimpleCalculation = loadSimpleCalculator({
        vue: { ...vue, onBeforeUnmount() {} },
        '@/store/pinia/account': { useAccountStore: () => ({ currentAccountId: vue.ref(1) }) },
        '@/store/pinia/artifact': { useArtifactStore: () => ({ artifacts: stock, getArtifact: id => stock.value.get(id) }) },
        '@/store/pinia/preset': { usePresetStore: () => ({ presets: vue.ref(presets), getPreset: name => presets[name] }) },
        '@/store/pinia/miyoushe': { useMiyousheStore: () => ({ data: vue.ref({ entries: [] }), selectedUid: vue.ref('') }) },
        '@/assets/_gen_character': { default: characters }, '@buff': {}, '../../../beta-data/dsl-skill-names.json': {},
        '@/composables/character': { defaultCharacterSkill: () => ({}) },
        '@/composables/enemy': { newEnemyConfig: () => null },
        '@/utils/artifacts': { newDefaultArtifactConfigForWasm: () => ({}) },
        '@/utils/preset': { newArtifactSetTypes: () => ({}), artifactSetNamesToConstraintSetMode: () => 'Any' },
        '@/utils/preset-workflow.mjs': { snapshotPreset: p => p },
        '@/utils/converter': { convertArtifact: a => a },
        '@/import/role-presets': { artifactExclusionGroups: () => [] },
        '@/algorithms/artifact-ownership.mjs': ownership, '@/algorithms/calculation-history.mjs': history,
        '@/algorithms/simple-calculation.mjs': { ...simple, simpleScene: () => ({}) },
        '@/native/simple-calculation.mjs': {
            prepareCompanion: member => ({ ...member, fields: [] }),
            simpleInput: () => ({ ...input, algorithm: 'AStar', requireFullBuild: true, target_function: {name:'MaxATK'} }),
        },
        '@/native/optimize.mjs': optimize, '@/native/single.mjs': single,
        '@/store/calculation-history': { calculationHistory: {
            start(row, detail, work) {
                const controller = new AbortController()
                const promise = work({ signal: controller.signal, onProgress() {} }).then(result => saved = result)
                return { controller, promise }
            },
        }},
    })
    globalThis.isTauri = true
    globalThis.window = { crypto }
    const scope = vue.effectScope()
    t.after(() => { scope.stop(); clearMocks(); delete globalThis.window; delete globalThis.isTauri })
    // The excluded original always out-scores its replacement. A teammate's
    // equipment must never enter the candidate list, even after a re-run.
    mockIPC((_, {request}) => {
        if (request.operation === 'score') return {value: 120}
        assert.equal(request.operation, 'search')
        assert.ok(request.inventory.every(item => !companion.includes(item.id)))
        const original = request.inventory.some(item => item.id === 17)
        return {complete:true, original_in_range:true, rows:[{
            ids: original ? worn : [1, 5, 9, 13, 18], value: original ? 120 : 100,
        }]}
    })
    const page = scope.run(() => useSimpleCalculation({
        reservedPieces: (_, __, excluded, team) => new Set([...excluded, ...team]),
    }, () => {}, String))
    page.slots.value[0] = { name:'Mavuika', preset:'target', set:'any' }
    page.slots.value[1] = { name:'Zhongli', preset:'teammate', set:'any' }
    const head = stock.value.get(17)
    for (const [level, omit, expected] of [[15, false, 18], [16, false, 17], [20, true, 18], [20, false, 17]]) {
        Object.assign(head, {level, omit})
        await vue.nextTick()
        await page.run()
        assert.equal(page.error.value, '')
        const result = page.result.value
        assert.equal(result.before, 120)
        assert.equal(result.best, expected === 17 ? 120 : 100)
        assert.equal(result.pieces[4].id, expected)
        assert.equal(saved.summary.members[0].artifacts[4].id, expected)
        assert.deepEqual(result.simpleTeamArtifactIds, companion)
        assert.deepEqual(saved.detail.view.simpleTeamArtifactIds, companion)
    }
    stock.value.get(18).omit = true
    await vue.nextTick()
    assert.equal(page.result.value, null)
    stock.value.get(18).omit = false
    await vue.nextTick()
    await page.run()
    assert.equal(page.result.value.best, 120)
    stock.value.get(18).contentHash = 'edited'
    await vue.nextTick()
    assert.equal(page.result.value, null)
})
