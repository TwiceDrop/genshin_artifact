import assert from 'node:assert/strict'
import test from 'node:test'
import { JSDOM } from 'jsdom'
import { loadSimpleComponent } from './helpers/simple-calculator.mjs'
import { buildIds } from '../src/algorithms/calculation-history.mjs'

const { window } = new JSDOM('<main></main>')
for (const key of ['window', 'document', 'Element', 'HTMLElement', 'SVGElement', 'Node']) globalThis[key] = window[key]
const vue = await import('vue')
const { h, nextTick, ref, shallowRef } = vue
const simple = await import('../src/algorithms/simple-calculation.mjs')
const comparisonApi = await import('../src/composables/artifactComparison.mjs')

test('带入专业模式使用页面上的最优或所选候选，保留队友占用和历史原装', async t => {
    const current = [62, 45, 71, 18, 32]
    const best = [91, 45, 71, 18, 32]
    const second = [73, 45, 71, 18, 32]
    const teammates = [92, 88, 56, 42, 69]
    const items = Object.fromEntries([...current, 91, 73].map(id => [id, {
        id, level:20, mainTag:{name:'lifeStatic',value:4780}, normalTags:[{name:'critical',value:0.039}],
    }]))
    const gear = ids => ids.map(id => items[id])
    const preset = { artifactIds: current.slice(), constraint: { setNames: [] }, buffs: [{ name: 'SucroseTalent2' }] }
    const result = shallowRef({
        preset, items, simpleTeamArtifactIds: teammates, equipment: gear(current), pieces: gear(best),
        before: 80000, best: 100000, input: { enemy: { level: 90, pyro_res: 0.1 } },
        results: [
            { flower: 91, feather: 45, sand: 71, goblet: 18, head: 32, value: 100000 },
            { flower: 73, feather: 45, sand: 71, goblet: 18, head: 32, value: 96000 },
        ],
    })
    const imports = {
        vue, '@/i18n/i18n': { useI18n: () => ({ ta: String, t: String }) },
        '@/assets/_gen_character': { default: { HuTao: { nameLocale: '胡桃', config: [], configSkill: [] } } },
        '@/algorithms/simple-calculation.mjs': simple,
        '@/components/ui/UiButton.vue': { default: 'button' },
    }
    const comparison = loadSimpleComponent('SimpleComparison.vue', {
        ...imports, '@buff': {}, '@/assets/artifacts': {}, '@/utils/converter': {},
        '@/algorithms/reaction-labels.mjs': {}, '@/algorithms/artifact-set-summary.mjs': {},
        '@/algorithms/calculation-history.mjs': { buildIds },
        '@/composables/artifactComparison.mjs': comparisonApi,
        '@/components/display/ArtifactDisplay.vue': { default: () => null },
        './OptimizationResultsDialog.vue': { default: (props, { emit }) =>
            h('button', { onClick: () => { emit('select', 2); emit('update:modelValue', false) } }, '第 2 套') },
    })
    const calculator = loadSimpleComponent('SimpleCalculator.vue', {
        ...imports, './SimpleComparison.vue': { default: comparison }, './SimpleMember.vue': { default: () => null },
        '@/components/ui/UiNumberInput.vue': { default: 'input' },
        './useSimpleCalculation': { useSimpleCalculation: () => ({
            slots: ref([{ name: 'HuTao' }]), members: ref([]), team: ref([]), busy: ref(false), result,
            scene: ref({ character: { name: 'HuTao' }, resonance: [], selfBuffs: [],
                entry: { title: '普攻', text: '重击', reaction: 'normal' } }),
        }) },
    })
    const root = document.querySelector('main')
    const transfers = []
    const app = vue.createApp(calculator, { onProfessional: (...args) => transfers.push(args) })
    app.mount(root)
    t.after(() => app.unmount())
    const click = async label => {
        const button = [...root.querySelectorAll('button')].find(b => b.textContent === label)
        assert.ok(button && !button.disabled, label)
        button.click()
        await nextTick()
    }
    await click('带入专业模式')
    await click('比较候选')
    await click('第 2 套')
    await click('带入专业模式')
    await click('仓库最优')
    await click('带入专业模式')
    assert.deepEqual(transfers, [best, second, best].map(ids => [
        { ...preset, artifactIds: ids }, gear(ids), teammates,
    ]))
    assert.deepEqual(preset.artifactIds, current)
    result.value = { ...result.value, pieces: gear(current), best: 80000 }
    await nextTick()
    assert.match(root.textContent, /五件未变/)
    const updated = gear(current)
    updated[0] = { ...updated[0], normalTags:[{name:'critical',value:0.117}] }
    result.value = { ...result.value, pieces:updated, best:95000 }
    await nextTick()
    assert.doesNotMatch(root.textContent, /五件未变/)
    assert.equal(root.querySelectorAll('.pieces .changed').length, 1)
})
