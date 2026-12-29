import test from 'node:test'
import assert from 'node:assert/strict'
import { setImmediate as settle } from 'node:timers/promises'
import { effectScope, nextTick, ref } from 'vue'
import { useNativeResult } from '../src/native/use-result.mjs'
import { useDamageBaseline, useDslPreviewRequest, usePreviewDisplay, useStableScoreContext } from '../src/pages/NewArtifactPlanPage/usePreviewDisplay.mjs'
import { simpleObjective } from '../src/algorithms/simple-calculation.mjs'
import { generateDsl } from '../src/algorithms/dsl-generator.mjs'
import { damageComparison } from '../src/algorithms/damage-comparison.mjs'
import { equippedScoreContext } from '../src/algorithms/artifact-score/score.mjs'
import { createSingleCalculator } from '../src/native/single.mjs'
import { createSkillPreview, sliderHit, sliderPlan } from '../src/pages/NewArtifactPlanPage/skill-slider-preview.mjs'

test('带入专业模式自动显示简化多档目标，手改生成器后不再标为均值', async t => {
    const scope = effectScope()
    t.after(() => scope.stop())
    const scene = { character:{ name:'Neuvillette' }, resonance:[], selfBuffs:[],
        generator:{ entries:[{ token:'CA', reaction:'vaporize', value:'e', params:{}, infusion:'None', count:1 }] } }
    const weapon = { name:'TheWidsith' }
    const companion = { name:'Sucrose', character:{}, effects:[], fields:['elemental_mastery'],
        values:{ elemental_mastery:480 }, initial:{ elemental_mastery:480 },
        rollValues:[400,400,640].map(elemental_mastery => ({ elemental_mastery })) }
    const mode = ref('normal'), generator = ref({ character:'Neuvillette', entries:[] })
    const { rollCount, request, editGenerator } = scope.run(() => useDslPreviewRequest(generator, mode, [mode]))
    assert.equal(request.value, 0)
    for (const [team, count] of [[[],3], [[companion],9]]) {
        const profile = simpleObjective(scene, weapon, team, {})
        generator.value = JSON.parse(JSON.stringify(profile.simpleGenerator))
        mode.value = 'generator'
        await nextTick()
        assert.equal(generateDsl(generator.value), profile.target_function.dsl_source)
        assert.equal(rollCount.value, count)
        assert.ok(request.value)
    }
    mode.value = 'dsl'
    await nextTick()
    assert.equal(rollCount.value, 0)
    assert.equal(request.value, 0)
    mode.value = 'generator'
    await nextTick()
    assert.equal(rollCount.value, 9)
    editGenerator({ ...generator.value, entries: generator.value.entries.slice(1) })
    await nextTick()
    assert.equal(rollCount.value, 0)
    assert.equal(request.value, 0)
    assert.equal(generator.value.entries.length, 8)
})

test('固定伤害保留增删词条前的各列和反应，取消后恢复最新配装对比', t => {
    const scope = effectScope()
    t.after(() => scope.stop())
    const current = ref({ element: 'Pyro', normal: { expectation: 5210, critical: 6300, non_critical: 4200 },
        melt: { expectation: 10420 }, vaporize: { expectation: 7815 } })
    const gear = ref(null)
    const { baseline, pinned, toggle } = scope.run(() => useDamageBaseline(current, gear, [ref('Amber')]))
    assert.equal(baseline.value, null)
    toggle()
    current.value.normal.expectation = 5731
    current.value.melt.expectation = 11462
    gear.value = { element: 'Pyro', normal: { expectation: 4000 } }
    assert.equal(pinned.value, true)
    assert.equal(damageComparison(current.value.normal.expectation, baseline.value.normal.expectation).percent, '+10.00%')
    assert.equal(baseline.value.melt.expectation, 10420)
    current.value = null
    current.value = { element: 'Pyro', normal: { expectation: 4689, critical: 5670, non_critical: 3780 } }
    assert.deepEqual(baseline.value.normal, { expectation: 5210, critical: 6300, non_critical: 4200 })
    assert.equal(baseline.value.vaporize.expectation, 7815)
    assert.equal(damageComparison(current.value.normal.expectation, baseline.value.normal.expectation).delta, '-521')
    toggle()
    assert.equal(pinned.value, false)
    assert.equal(baseline.value, gear.value)
})

test('切换技能、角色或账号清除固定的星月反应伤害', async t => {
    const scope = effectScope()
    t.after(() => scope.stop())
    const identity = [ref(1), ref('Anastasya'), ref(3)]
    const current = ref({ direct_stellarconduct: { expectation: 123 }, direct_moonelectro: { expectation: 456 } })
    const { baseline, toggle } = scope.run(() => useDamageBaseline(current, ref(null), identity))
    for (const key of identity) {
        toggle()
        assert.deepEqual(baseline.value, current.value)
        key.value = key.value === 'Anastasya' ? 'Amber' : key.value + 1
        await nextTick()
        assert.equal(baseline.value, null)
    }
})

test('slider steps use the corresponding native row and never cross hits or combat inputs', async () => {
    const calls = []
    const run = createSkillPreview(createSingleCalculator(({ skills }) => {
        calls.push(skills.length)
        return { analyses: skills.map(({ config, index }) => ({
            kind: 'damage', element: 'Pyro', normal: { expectation: index + config.Amber.ratio ** 2 * 100 },
        })) }
    }))
    const fields = [{ name: 'ratio', type: 'float', min: 0, max: 1 }]
    const input = { character: { name: 'Amber' }, weapon: { name: 'HuntersBow' }, artifacts: [], buffs: [], enemy: { level: 90 } }
    const configs = ratio => ({ Amber: { ratio } })
    const skills = ratio => [1, 2].map(index => ({ index, config: configs(ratio) }))
    const signal = new AbortController().signal
    const plan = sliderPlan(fields, input, 'None', 2)
    const first = await run(input, skills(0.5), 'None', signal, plan)
    assert.equal(first.hits.get(2).value.normal.expectation, 27)
    assert.equal(sliderHit(first, plan, configs(1)).value.normal.expectation, 102)
    assert.equal(sliderHit(first, plan, configs(0)).value.normal.expectation, 2)
    assert.equal(sliderHit(first, sliderPlan(fields, input, 'None', 1), configs(1)), undefined)
    await run(input, skills(1), 'None', signal, plan)
    assert.deepEqual(calls, [12, 2])
    input.enemy.level++
    assert.equal(sliderHit(first, sliderPlan(fields, input, 'None', 2), configs(1)), undefined)
})

test('a damage-only change preserves the mark context but a changed scoring stat refreshes it', async t => {
    const scope = effectScope()
    t.after(() => scope.stop())
    const preview = ref({ value: { attributes: { elemental_mastery: { base: 79 } } } })
    const context = scope.run(() => {
        const display = usePreviewDisplay(preview, [ref('Keqing')])
        return useStableScoreContext(() => equippedScoreContext({
            character: { name: 'Keqing' }, label: '刻晴', element: 'Electro',
            panel: display.value?.attributes, items: [],
        }))
    })
    const initial = context.value
    assert.equal(initial.options.charAttrs.mastery, 79)
    preview.value = { pending: true, value: null }
    await nextTick()
    assert.equal(context.value, initial)
    preview.value = { value: { attributes: { elemental_mastery: { base: 79 } } } }
    await nextTick()
    assert.equal(context.value, initial)
    preview.value = { value: { attributes: { elemental_mastery: { base: 80 } } } }
    await nextTick()
    assert.equal(context.value.options.charAttrs.mastery, 80)
})

test('slider keeps the displayed hit through team and preview requests without exposing stale calculation data', async t => {
    const scope = effectScope()
    t.after(() => scope.stop())
    const ratio = ref(0.6), character = ref('Amber'), jobs = []
    const { team, preview, display } = scope.run(() => {
        const team = useNativeResult(() => {
            const name = character.value, value = ratio.value
            return new Promise(resolve => jobs.push(() => resolve({ name, value })))
        })
        const preview = useNativeResult(() => {
            const input = team.value.value
            if (!input) return null
            return new Promise(resolve => jobs.push(() => resolve({ damage: input.value * 1000 })))
        })
        return { team, preview, display: usePreviewDisplay(preview, [character], team) }
    })
    await nextTick()
    assert.equal(display.value, null)
    jobs.shift()()
    await settle()
    jobs.shift()()
    await settle()
    assert.equal(display.value.damage, 600)

    ratio.value = 0.7
    await settle()
    assert.equal(team.value.pending, true)
    assert.equal(preview.value.value, null)
    assert.equal(display.value?.damage, 600)
    jobs.shift()()
    await settle()
    assert.equal(preview.value.pending, true)
    assert.equal(display.value.damage, 600)
    jobs.shift()()
    await settle()
    assert.equal(display.value.damage, 700)

    character.value = 'Lisa'
    await settle()
    assert.equal(display.value, null)
})

test('a superseded preview cannot replace the display, and failures clear it', async t => {
    const scope = effectScope()
    t.after(() => scope.stop())
    const level = ref(1), jobs = []
    const { preview, display } = scope.run(() => {
        const preview = useNativeResult(() => {
            const damage = level.value * 100
            return new Promise((resolve, reject) => jobs.push({ finish: () => resolve({ damage }), reject }))
        })
        return { preview, display: usePreviewDisplay(preview, [ref('Amber')]) }
    })
    await nextTick()
    jobs[0].finish()
    await settle()
    level.value++
    await nextTick()
    assert.equal(display.value?.damage, 100)
    level.value++
    await nextTick()
    jobs[2].finish()
    await settle()
    jobs[1].finish()
    await settle()
    assert.equal(display.value.damage, 300)
    level.value++
    await nextTick()
    jobs[3].reject(new Error('preview failed'))
    await settle()
    assert.equal(display.value, null)
    assert.equal(preview.value.error, 'preview failed')
})
