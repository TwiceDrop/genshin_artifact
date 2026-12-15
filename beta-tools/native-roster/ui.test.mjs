import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mockIPC, clearMocks } from '@tauri-apps/api/mocks'
import { createRenderer, effectScope, nextTick, ref } from 'vue'
import { setImmediate as tick } from 'node:timers/promises'
import { createArtifactLoadout } from '../../src/algorithms/artifact-loadout-export.mjs'
import { rosterAttributes } from '../../src/algorithms/roster-attributes.mjs'
import { uniqueArtifactSubstatValue } from '../../src/algorithms/roster-panel-rolls.mjs'
import { recognizeWithBackup } from '../../src/import/screenshot-ocr-retry.mjs'
import { nativeCompareRolls, nativeRoster, nativeWeaponStats } from '../../src/native/roster.mjs'
import { latest, useNativeResult } from '../../src/native/use-result.mjs'
import { syntheticGear } from '../native-transport/gear.mjs'

const equipment = () => ({
    character: {name:'Kaeya', level:60, ascend:true, constellation:2, params:{}, uid:'synthetic'},
    weapon: {name:'DullBlade', level:90, ascend:false, refine:1},
    artifacts: syntheticGear(), buffs:[{name:'ResonancePyro2'}],
})

function host(t, handler) {
    const prev = process.env.VUE_APP_KUUTAR_NATIVE
    process.env.VUE_APP_KUUTAR_NATIVE = '1'
    globalThis.window = {crypto}
    globalThis.isTauri = true
    mockIPC((command, { request }) => {
        assert.equal(command, 'kuutar_calculate')
        assert.equal(request.operation, 'roster')
        return handler(JSON.parse(JSON.stringify(request.query)))
    })
    t.after(() => {
        clearMocks()
        delete globalThis.window
        delete globalThis.isTauri
        if (prev === undefined) delete process.env.VUE_APP_KUUTAR_NATIVE
        else process.env.VUE_APP_KUUTAR_NATIVE = prev
    })
}

test('details preserve source order and only send display properties', async t => {
    const gear = equipment()
    const sources = gear.artifacts.map((a, i) => [a.main_stat, ...a.sub_stats].map((_, j) => i + '/' + j))
    const old = rosterAttributes(gear, (i,j) => sources[i][j])
    host(t, query => {
        assert.equal(query.kind, 'panel')
        assert.deepEqual(query.sources, sources)
        assert.deepEqual(query.equipment.character, {name:'Kaeya', level:60, ascend:true, constellation:2})
        assert(!('buffs' in query.equipment))
        assert(!('id' in query.equipment.artifacts[0]))
        return Object.entries(old).map(([key, rows]) => [key, Object.entries(rows)])
    })
    const panel = await nativeRoster(gear, {sources})
    assert.equal(JSON.stringify(panel), JSON.stringify(old))
})

test('weapon candidates travel in a batch, absent screenshot values are unmeasured', async t => {
    const gear = equipment()
    const observed = { critical:'10.0', critical_damage:'', hp:null, def:undefined }
    let calls = 0
    host(t, query => {
        calls++
        if (query.kind === 'weapons') {
            assert.deepEqual(query.weapons.map(w => w.ascend), [false,true])
            return [{FIGHT_PROP_BASE_ATTACK: 185}, {FIGHT_PROP_BASE_ATTACK: 185}]
        }
        assert.equal(query.kind, 'compare')
        assert.deepEqual(query.targets, {critical:10,critical_damage:null,hp:null,def:null})
        return { critical:'11.7' }
    })
    assert.equal((await nativeWeaponStats([gear.weapon,{...gear.weapon,ascend:true}])).length, 2)
    assert.deepEqual(await nativeCompareRolls(gear, observed), {critical:'11.7'})
    assert.equal(calls, 2)
})

test('reactive panel keeps errors and pending state associated with the selected weapon', async t => {
    const requests = []
    const scope = effectScope()
    t.after(() => scope.stop())
    const name = ref('DullBlade')
    const result = scope.run(() => useNativeResult(signal =>
        new Promise((resolve, reject) => requests.push({ name: name.value, signal, resolve, reject }))))
    assert.deepEqual(result.value, { value: null, error: '', pending: true })
    assert.equal(requests.length, 0)
    await nextTick()
    assert.equal(requests.length, 1)
    name.value = 'SilverSword'
    await nextTick()
    assert.equal(requests[0].signal.aborted, true)
    assert.equal(requests[1].name, name.value)
    requests[1].resolve({atk: 23})
    requests[0].reject(new Error('stale'))
    await tick()
    assert.deepEqual(result.value, { value: {atk: 23}, error: '', pending: false })
    name.value = 'invalid'
    await nextTick()
    assert.deepEqual(result.value, { value: null, error: '', pending: true })
    requests[2].reject(new Error('[roster] weapon.name invalid'))
    await tick()
    assert.deepEqual(result.value, { value: null, error: '[roster] weapon.name invalid', pending: false })
})

test('inline results read immediately and report live failures through Vue', async t => {
    const requests = [], errors = []
    const name = ref('DullBlade')
    // A component scope lets Vue report asynchronous watcher errors without
    // using an application window or browser storage.
    const noop = () => {}
    const renderer = createRenderer({ createComment: () => ({}), insert: noop, remove: noop,
        parentNode: noop, nextSibling: noop })
    const app = renderer.createApp({
        setup() {
            latest(signal => new Promise((resolve, reject) => {
                requests.push({ name: name.value, signal, reject })
            }))
            return () => null
        },
    })
    app.config.errorHandler = error => errors.push(error)
    app.mount({})
    t.after(() => app.unmount())
    assert.equal(requests.length, 1)
    name.value = 'SilverSword'
    await nextTick()
    assert.equal(requests[0].signal.aborted, true)
    requests[0].reject(new DOMException('Cancelled', 'AbortError'))
    const active = new Error('[roster] weapon.name unavailable')
    requests[1].reject(active)
    await tick()
    assert.deepEqual(errors, [active])
})

test('loadout totals come from the export panel and changing equipment cannot mix snapshots', async t => {
    const gear = equipment()
    const tags = {HPFixed:'lifeStatic', ATKFixed:'attackStatic', ATKPercentage:'attackPercentage',
        HPPercentage:'lifePercentage', PyroBonus:'fireBonus', CriticalRate:'critical', CriticalDamage:'criticalDamage',
        Recharge:'recharge', ElementalMastery:'elementalMastery'}
    const convert = ([key,value]) => ({name:tags[key],value})
    const items = gear.artifacts.map((a,i) => ({ ...a, position:['flower','feather','sand','cup','head'][i],
        setName:a.set_name, mainTag:convert(a.main_stat), normalTags:a.sub_stats.map(convert) }))
    const input = { ...gear, name:'Kaeya', items, setLabel:v=>v }
    const prev = process.env.VUE_APP_KUUTAR_NATIVE
    let expected
    try {
        process.env.VUE_APP_KUUTAR_NATIVE = '0'
        expected = createArtifactLoadout(input)
    } finally {
        if (prev === undefined) delete process.env.VUE_APP_KUUTAR_NATIVE
        else process.env.VUE_APP_KUUTAR_NATIVE = prev
    }
    host(t, ({kind,equipment}) => {
        assert.equal(kind, 'export')
        assert.equal(equipment.artifacts[0].main_stat[1],4780)
        for (const item of equipment.artifacts) item.sub_stats = item.sub_stats.map(([key,n]) =>
            [key, uniqueArtifactSubstatValue(item.star, item.level, key, n)])
        return Object.entries(rosterAttributes(equipment)).map(([key,rows])=>[key,Object.entries(rows)])
    })
    const actual = createArtifactLoadout(input)
    items[0].mainTag.value = 0
    gear.artifacts[0].main_stat[1] = 0
    assert.deepEqual(await actual, expected)
})

test('OCR waits for the asynchronous panel result and notices cancellation during comparison', async () => {
    const controller = new AbortController()
    const sample = { drafts: [{position:'flower',setName:'sample',level:0,star:2,mainTag:{name:'hp',value:'100'},normalTags:[]}] }
    const read = () => sample
    let retries = 0
    const retry = () => { retries++; return sample }
    await recognizeWithBackup(controller.signal, read, retry, ['primary','secondary'], async () => false)
    assert.equal(retries,1)
    await assert.rejects(recognizeWithBackup(controller.signal, read, retry, ['primary','secondary'], async () => {
        controller.abort()
        return true
    }), {name:'AbortError'})
    assert.equal(retries,1)
})
