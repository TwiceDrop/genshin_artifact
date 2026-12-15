import assert from 'node:assert/strict'
import { test } from 'node:test'
import { setImmediate } from 'node:timers/promises'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { effectScope, reactive } from 'vue'
import { createTeamContextSource } from '../src/algorithms/single-team-presets.mjs'
import { nativeSingleTeamContext } from '../src/native/support.mjs'
import { useNativeResult } from '../src/native/use-result.mjs'

function host(t, handle) {
    globalThis.isTauri = true
    globalThis.window = { crypto }
    mockIPC(handle)
    t.after(() => {
        clearMocks()
        delete globalThis.isTauri
        delete globalThis.window
    })
}

const character = { name: 'Qiqi', level: 90, ascend: false, constellation: 6, skill1: 9, skill2: 9, skill3: 9,
    params: { Qiqi: { stellar_conduct_state: true } } }
const weapon = { name: 'DullBlade', level: 90, ascend: false, refine: 1, params: 'NoConfig' }
const feather = { id: 0, set_name: 'GladiatorsFinale', slot: 'Feather', level: 20, star: 5,
    main_stat: ['ATKFixed', 311], sub_stats: [] }
const recipient = { character: { name: 'Fischl' }, target_function: { name: 'MaxATK' },
    buffs: [{ name: 'QiqiTalent2StellarConduct', config: 'NoConfig', source_id: 'preset:healer' }] }
const options = { artifactEffectMode: 'auto', artifactConfig: { config_thundersoother: { rate: 0 } } }

test('one request reads only selected gear and enabled donor buffs, preserving the saved preset and manual entries', async t => {
    const item = { character, weapon, artifactIds: [-1, 0, null, -1, -1], artifactEffectMode: 'custom',
        artifactConfig: { config_noblesse_oblige: { rate: 0.2 } },
        buffs: [{ name: 'ATKFixed', config: { ATKFixed: { value: 10 } }, source_id: 'another' },
            { name: 'HPFixed', config: { HPFixed: { value: 300 } }, lock: true }] }
    const presets = { healer: { item }, other: { item: { artifactIds: [8] } } }
    const selected = createTeamContextSource('healer', presets.healer)
    selected.triggers.qiqiC6 = true
    const before = structuredClone({ recipient, presets, selected, options, feather })
    const automatic = { name: 'QiqiC6StellarConduct', source_character: 'Qiqi', source_id: selected.sourceId,
        source_effect: 'preset:healer:QiqiC6StellarConduct', config: { QiqiC6StellarConduct: { atk: 1029 } } }
    const effectNames = ['QiqiTalent2StellarConduct', automatic.name]
    const effectiveArtifactConfig = { config_thundersoother: { rate: 1 } }
    host(t, (command, { request }) => {
        assert.equal(command, 'kuutar_calculate')
        assert.equal(request.operation, 'support')
        assert.equal(request.character, 'Fischl')
        assert.equal(request.target, 'MaxATK')
        assert.equal(request.artifact_effect_mode, 'auto')
        assert.deepEqual(request.artifact_config, options.artifactConfig)
        assert.deepEqual(JSON.parse(JSON.stringify(request.buffs)), [{ name: 'QiqiTalent2StellarConduct', source_id: 'preset:healer' }])
        assert.deepEqual(JSON.parse(JSON.stringify(request.sources)), [{
            source_id: selected.sourceId, triggers: selected.triggers,
            input: { character, weapon, artifacts: [feather], artifact_config: item.artifactConfig,
                buffs: [{ name: 'ATKFixed', config: { ATKFixed: { value: 10 } } }] },
        }])
        return { sources: [{ automatic: [automatic], effectNames }], effectiveArtifactConfig }
    })
    const result = await nativeSingleTeamContext(recipient, [selected], presets, id => {
        assert.equal(id, 0)
        return { local: feather }
    }, stored => stored.local, options)
    assert.deepEqual(result, {
        issues: [], automatic: [automatic], buffs: [...recipient.buffs, automatic], effectiveArtifactConfig,
        sources: [{ presetName: 'healer', sourceId: selected.sourceId, characterName: 'Qiqi', artifactCount: 1, effectNames }],
        team_context: [{ source_id: selected.sourceId, preset_name: 'healer', triggers: selected.triggers }],
    })
    assert.deepEqual({ recipient, presets, selected, options, feather }, before)
})

test('missing host and native errors propagate even when there are no linked teammates', async t => {
    const call = () => nativeSingleTeamContext(recipient, [], {}, undefined, undefined, options)
    await assert.rejects(call(), { stage: 'ipc', field: 'platform' })
    host(t, () => { throw { stage: 'input', field: 'character.name', reason: 'missing' } })
    await assert.rejects(call(), { stage: 'input', field: 'character.name', reason: 'missing' })
})

test('early and in-flight cancellation discard the context without retrying', async t => {
    const controller = new AbortController()
    let calculations = 0
    let cancelled
    host(t, (command, { id }) => {
        if (command === 'kuutar_cancel') {
            cancelled = id
            return
        }
        calculations++
        controller.abort()
        assert.equal(cancelled, id)
        return { sources: [], effectiveArtifactConfig: {} }
    })
    const call = signal => nativeSingleTeamContext(recipient, [], {}, undefined, undefined, { ...options, signal })
    await assert.rejects(call(AbortSignal.abort()), { name: 'AbortError' })
    await assert.rejects(call(controller.signal), { name: 'AbortError' })
    assert.equal(calculations, 1)
})

test('bad selections remain in order around a failed panel and never alter the inventory', async t => {
    const presets = {
        missingGear: { character, weapon, artifactIds: [3] },
        healer: { character: { ...character, name: 'Vesna' }, weapon, artifactIds: [0] },
    }
    const selected = ['missingGear', 'healer', 'deleted'].map(key => createTeamContextSource(key, presets[key]))
    const before = structuredClone(presets)
    host(t, (command, { request }) => {
        assert.equal(request.sources.length, 1)
        assert.equal(request.sources[0].source_id, 'preset:healer')
        return { sources: [{ error: '[input] sources[0].input.weapon.level: invalid' }], effectiveArtifactConfig: {} }
    })
    const result = await nativeSingleTeamContext(recipient, selected, presets, id => id === 0 ? feather : undefined, a => a, options)
    assert.deepEqual(result.issues, [
        '队友预设「missingGear」有圣遗物已从库存删除，请重新保存装备。',
        '队友预设「healer」无法计算来源面板：[input] sources[0].input.weapon.level: invalid',
        '队友预设「deleted」已不存在，请重新选择。',
    ])
    assert.deepEqual(result.buffs, recipient.buffs)
    assert.deepEqual(result.team_context, [])
    assert.deepEqual(presets, before)
})

test('editing a nested set or manual buff invalidates the old Vue job before the host responds', async t => {
    const scope = effectScope()
    const jobs = []
    const cancelled = []
    host(t, (command, { id, request }) => {
        if (command === 'kuutar_cancel') return cancelled.push(id)
        return new Promise(resolve => jobs.push({ id, request, resolve }))
    })
    const settings = reactive(structuredClone(options))
    settings.artifactEffectMode = 'custom'
    const active = reactive({ character: { name: 'Kaeya' }, buffs: [{ name: 'ATKFixed', config: { ATKFixed: { value: 300 } } }] })
    const result = scope.run(() => useNativeResult(signal =>
        nativeSingleTeamContext(active, [], {}, undefined, undefined, { ...settings, signal })))
    try {
        await setImmediate()
        assert.equal(jobs.length, 1)
        settings.artifactConfig.config_thundersoother.rate = 0.75
        await setImmediate()
        assert.equal(jobs.length, 2)
        assert.equal(jobs[0].request.artifact_config.config_thundersoother.rate, 0)
        active.buffs[0].config.ATKFixed.value = 450
        await setImmediate()
        assert.equal(jobs.length, 3)
        assert.deepEqual(cancelled, [jobs[0].id, jobs[1].id])
        for (const job of [...jobs].reverse()) job.resolve({ sources: [], effectiveArtifactConfig: job.request.artifact_config })
        await setImmediate()
        assert.equal(result.value.value.effectiveArtifactConfig.config_thundersoother.rate, 0.75)
        assert.equal(result.value.value.buffs[0].config.ATKFixed.value, 450)
    } finally {
        scope.stop()
        for (const job of jobs) job.resolve({ sources: [], effectiveArtifactConfig: {} })
    }
})
