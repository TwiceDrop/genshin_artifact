import test from 'node:test'
import assert from 'node:assert/strict'
import { effectScope, nextTick, reactive } from 'vue'
import { setImmediate as settle } from 'node:timers/promises'
import { createSingleCalculator } from '../src/native/single.mjs'
import { useNativeResult } from '../src/native/use-result.mjs'
import { nativeScoringTask } from '../src/native/scoring.mjs'

function fixture() {
    return reactive({
        character: { name: 'Amber', params: { Amber: { c6_active: false } } },
        weapon: { name: 'HuntersBow', params: 'NoConfig' }, buffs: [], artifacts: [],
        skill: { index: 1, config: { Amber: { manual_detonation: false } } },
        enemy: { level: 90, pyro_res: 0.1 }, artifact_config: { stacks: 1 },
    })
}

const analysis = n => ({ results: [{ kind: 'damage', element: 'Pyro', normal: { expectation: n } }] })

test('native preview freezes the input, tracks nested changes and suppresses stale replies', async t => {
    const input = fixture(), calls = []
    const calculator = createSingleCalculator((request, { signal }) => new Promise(resolve => {
        calls.push({ request, signal, resolve })
    }))
    const scope = effectScope()
    t.after(() => scope.stop())
    const result = scope.run(() => useNativeResult(signal => calculator.preview(input, [input.skill], 'None', signal)))
    await nextTick()
    assert.equal(calls.length, 1)
    assert.equal(calls[0].request.infusion, null)
    input.skill.config.Amber.manual_detonation = true
    await nextTick()
    input.enemy.level = 100
    await nextTick()
    input.artifact_config.stacks = 2
    await nextTick()
    assert.equal(calls.length, 4)
    assert.equal(calls[0].request.skills[0].config.Amber.manual_detonation, false)
    assert.equal(calls[1].request.input.enemy.level, 90)
    assert.equal(calls[2].request.input.artifact_config.stacks, 1)
    assert.ok(calls.slice(0, 3).every(job => job.signal.aborted))
    for (const i of [3, 2, 1, 0]) {
        calls[i].resolve({ analyses: [analysis(i)] })
        await settle()
    }
    assert.equal(result.value.value.hits.get(1).value.normal.expectation, 3)
    assert.equal(result.value.error, '')
    scope.stop()
    assert.equal(calls[3].signal.aborted, true)
})

test('candidate details use a single request, preserve empty slots, and localize a row error', async () => {
    const input = fixture()
    let requests = 0
    const calculator = createSingleCalculator(async request => {
        requests++
        assert.equal(request.operation, 'build_previews')
        assert.equal(request.infusion, 'Pyro')
        assert.deepEqual(request.builds, [[], [{ id: 77, slot: 'Feather' }]])
        return [{ ...analysis(10), attributes: [], recharge: 1.25 },
            { error: { stage: 'input', field: 'builds[1].artifacts[0]', reason: 'bad item' } }]
    })
    const result = await calculator.builds(input, [[], [{ id: 77, slot: 'Feather', owner: 'ignored' }]], 'Pyro')
    assert.equal(requests, 1)
    assert.equal(result[0].analysis.normal.expectation, 10)
    assert.equal(result[0].recharge, 1.25)
    assert.equal(result[1].error, '[input] builds[1].artifacts[0] bad item')
})

test('curve completion includes points delivered late by the bridge exactly once', async () => {
    const points = [0, 1, 2].map(rolls => ({ rolls }))
    const messages = []
    let late
    const task = nativeScoringTask(async (_, { onProgress }) => {
        onProgress({ detail: { point: points[0] } })
        late = () => onProgress({ detail: { point: points[2] } })
        return { points, evaluations: 8 }
    }, 'curve')
    task.onmessage = ({ data }) => messages.push(data)
    await task.postMessage({ id: 8, input: fixture(), reaction: 'normal', fumo: 'None', options: {} })
    late()
    assert.deepEqual(messages.map(m => m.point?.rolls ?? m.type), [0, 1, 2, 'done'])
    assert.ok(messages.every(m => m.id === 8))
})
