import test from 'node:test'
import assert from 'node:assert/strict'
import pkg from '../package.json' with { type: 'json' }
import { TEAM_ACTION_RULES_VERSION } from '../beta-data/team-engine/rules-version.mjs'
import { defaultSyncSettings, normalizeSyncSettings, mergeForUpload, mergeForDownload, hasDisabledProfileFields } from '../src/cloud/sync-categories.mjs'
import { createProfileSync, SYNC_KEY } from '../src/cloud/profile-sync-core.mjs'

const KEYS = ['name', 'artifacts', 'presets', 'kumi', 'miyoushe', 'comparisonSettings', 'teamDpsConfigurations', 'teamDpsTasks']
const make = tag => Object.fromEntries(KEYS.map(key => [key, key === 'name' ? tag : { from: tag, key }]))

test('默认全开，缺项补齐，只有明确 false 才关闭', () => {
    assert.deepEqual(Object.values(defaultSyncSettings()), Array(5).fill(true))
    const settings = normalizeSyncSettings({ artifacts: false, uid: 0, cookie: false, bogus: false })
    assert.equal(settings.artifacts, false)
    assert.equal(settings.uid, true)
    assert.equal('cookie' in settings, false)
    assert.equal('bogus' in settings, false)
    assert.deepEqual(normalizeSyncSettings(null), defaultSyncSettings())
})

test('上传：关闭的类别取云端原值，字段齐全；全开时等于本机', () => {
    const local = make('local'), remote = make('remote')
    const merged = mergeForUpload(local, remote, { artifacts: false, characters: false })
    assert.deepEqual(Object.keys(merged).sort(), [...KEYS].sort())
    for (const key of ['artifacts', 'presets', 'kumi', 'comparisonSettings']) assert.deepEqual(merged[key], remote[key])
    for (const key of ['name', 'miyoushe', 'teamDpsConfigurations', 'teamDpsTasks']) assert.deepEqual(merged[key], local[key])
    assert.deepEqual(mergeForUpload(local, remote, defaultSyncSettings()), local)
    assert.equal(local.artifacts.from, 'local')
})

test('上传：云端还没有版本时关闭的类别为 null（档案校验允许）', () => {
    assert.equal(mergeForUpload(make('local'), null, { teams: false }).teamDpsTasks, null)
})

test('拉取：关闭的类别保留本机，名称始终取云端', () => {
    const local = make('local'), remote = make('remote')
    const merged = mergeForDownload(local, remote, { uid: false, teams: false })
    assert.deepEqual(merged.miyoushe, local.miyoushe)
    assert.deepEqual(merged.teamDpsTasks, local.teamDpsTasks)
    assert.deepEqual(merged.artifacts, remote.artifacts)
    assert.equal(merged.name, 'remote')
    assert.equal(hasDisabledProfileFields({ cookie: false, history: false }), false)
})

function harness(initialLocal, remoteRevision) {
    const store = new Map(), puts = []
    const state = { local: initialLocal, remote: remoteRevision }
    const api = async (path, method = 'GET', body) => {
        if (path === 'config') return { url: 'https://x', user: { id: 'u' } }
        if (method === 'PUT') {
            puts.push(body)
            if (state.failure) throw state.failure
            return { revision: { revision: state.remote.revision + 1 } }
        }
        if (path === 'v1/profiles' && method === 'POST') return { profile: { id: 'p' } }
        if (path === 'v1/profiles?includeDeleted=true') return { profiles: [] }
        if (path === 'v1/profiles/p') return { profile: { revision: state.remote.revision, deletedAt: null }, revision: state.remote }
        throw new Error('unexpected ' + path)
    }
    let n = 0
    const sync = createProfileSync({
        api, currentAccountId: () => 1, accountNames: () => ({}), canRestore: () => true,
        storage: { getItem: async key => store.get(key), setItem: async (key, value) => { store.set(key, JSON.parse(JSON.stringify(value))) }, subscribeMutations: () => () => {} },
        capture: async () => JSON.parse(JSON.stringify(state.local)),
        restore: async (id, data) => { state.local = data },
        createLocal: async () => {}, uuid: () => `00000000-0000-4000-8000-${String(++n).padStart(12, '0')}`,
    })
    return { sync, puts, state, store }
}

test('明确超限后减少同步内容会重新组装档案，连接失败仍原样重试', async () => {
    for (const status of [413, 502, undefined]) {
        const h = harness(make('local'), { revision: 0, data: null })
        h.state.failure = Object.assign(new Error('合成失败'), { status })
        await h.sync.createCurrent()
        assert.deepEqual(h.store.get(SYNC_KEY).bindings[0].pending.data, make('local'))
        await h.sync.setSyncSettings({ artifacts: false })
        h.state.failure = null
        await h.sync.tick()
        assert.equal(h.puts.length, 2)
        if (status === 413) {
            assert.notEqual(h.puts[1].operationId, h.puts[0].operationId)
            assert.equal(h.puts[1].data.artifacts, null)
        } else assert.deepEqual(h.puts[1], h.puts[0])
        assert.deepEqual(h.state.local, make('local'))
        assert.equal(h.store.get(SYNC_KEY).bindings[0].pending, null)
    }
})

test('后台每分钟检查一次，修改同步设置不额外触发同步', async t => {
    t.mock.timers.enable({ apis: ['setTimeout', 'setInterval'] })
    let checks = 0
    const sync = createProfileSync({
        api: async () => { checks++; return {} },
        storage: { getItem: async () => null, setItem: async () => {}, subscribeMutations: () => () => {} },
        accountNames: () => ({}),
    })
    await sync.start()
    t.after(() => sync.stop())
    await sync.setSyncSettings({ uid: false })
    t.mock.timers.tick(59_999)
    await new Promise(resolve => setImmediate(resolve))
    assert.equal(checks, 0)
    t.mock.timers.tick(1)
    await new Promise(resolve => setImmediate(resolve))
    assert.equal(checks, 1)
})

test('同步流程：关闭圣遗物后上传带云端原值，并记录上次同步时间', async () => {
    const h = harness(make('local'), { revision: 3, schemaVersion: 1, data: make('remote') })
    await h.sync.setSyncSettings({ artifacts: false })
    await h.sync.createCurrent()
    assert.equal(h.puts.length, 1)
    assert.deepEqual(h.puts[0].data.artifacts, make('remote').artifacts)
    assert.deepEqual(h.puts[0].data.presets, make('local').presets)
    assert.equal(typeof h.store.get('mona_cloud_profiles_v1').bindings[0].lastSyncedAt, 'string')
    assert.equal(h.store.get('mona_cloud_profiles_v1').syncSettings.artifacts, false)
})

test('同步流程：关闭圣遗物后拉取云端新版本不覆盖本机圣遗物', async () => {
    const h = harness(make('local'), { revision: 1, schemaVersion: 1, data: make('remote') })
    await h.sync.createCurrent()
    await h.sync.setSyncSettings({ artifacts: false })
    h.state.remote = { revision: 9, schemaVersion: 1, data: make('remote9') }
    await h.sync.tick()
    assert.equal(h.state.local.name, 'remote9')
    assert.deepEqual(h.state.local.presets, make('remote9').presets)
    assert.deepEqual(h.state.local.artifacts, make('local').artifacts)
})

test('本地改动只写变更计数，重启保留待提交的云档案并继续追踪新改动', async t => {
    const pending = { operationId: 'pending-operation', generation: 7, data: make('pending') }
    const binding = { bindingId: 'binding', scope: 'https://x\nu', localAccountId: 1, profileId: 'p',
        baseRevision: 2, localGeneration: 7, syncedGeneration: 6, enabled: true, status: 'error', pending }
    const store = new Map([[SYNC_KEY, { version: 1, deviceId: 'device', bindings: [binding], deletions: [] }]])
    const writes = [], uploads = []
    let notify
    const storage = {
        getItem: async key => structuredClone(store.get(key)),
        setItem: async (key, value) => { writes.push(key); store.set(key, structuredClone(value)) },
        subscribeMutations: callback => { notify = callback; return () => { notify = undefined } },
    }
    const create = () => createProfileSync({ storage, accountNames: () => ({ 1: 'local' }), canRestore: () => true,
        api: async (path, method, body) => {
            if (path === 'config') return { url: 'https://x', user: { id: 'u' } }
            if (path === 'v1/profiles/p/revisions' && method === 'PUT') {
                uploads.push(body)
                return { revision: { revision: 3 } }
            }
            throw new Error('unexpected ' + path)
        },
    })
    const original = create()
    t.after(() => original.stop())
    await original.start()
    writes.length = 0
    notify({ source: 'local', keys: ['mona_account_team_dps_task_fields_1'] })
    assert.equal(writes.length, 1)
    assert.notEqual(writes[0], SYNC_KEY)
    assert.deepEqual(store.get(writes[0]), { binding: 8 })
    assert.equal(store.get(SYNC_KEY).bindings[0].localGeneration, 7)
    assert.deepEqual(store.get(SYNC_KEY).bindings[0].pending, pending)
    original.stop()

    const restarted = create()
    t.after(() => restarted.stop())
    await restarted.start()
    assert.equal(store.get(SYNC_KEY).bindings[0].localGeneration, 8)
    assert.equal(store.get(SYNC_KEY).bindings[0].status, 'dirty')
    await restarted.tick()
    assert.deepEqual(uploads, [{ operationId: pending.operationId, data: pending.data }])
    const restored = store.get(SYNC_KEY).bindings[0]
    assert.equal(restored.syncedGeneration, 7)
    assert.equal(restored.localGeneration, 8)
    assert.equal(restored.status, 'dirty')
    assert.equal(restored.pending, null)
})

// In-memory service records conflicted PUTs as separate revisions, just like the profile API.
async function connectedAccount(t) {
    const prior = process.env.MONA_VERSION
    t.after(() => {
        if (prior === undefined) delete process.env.MONA_VERSION
        else process.env.MONA_VERSION = prior
    })
    process.env.MONA_VERSION = pkg.displayVersion
    const store = new Map(), uploads = [], conflicts = []
    let account = 1, notify, serial = 0
    const state = { local: make('initial'), head: null }
    function revision(data) {
        return { revision: ++serial, schemaVersion: 1, data: structuredClone(data) }
    }
    function advance(changes) { state.head = revision({ ...state.head?.data, ...changes }) }
    function edit(changes) {
        Object.assign(state.local, changes)
        notify({ source: 'local', keys: Object.keys(changes).map(key => 'mona_account_' + key + '_' + account) })
    }
    const api = async (path, method, body) => {
        if (path === 'config') return { url: 'https://x', user: { id: 'u' } }
        if (path === 'v1/profiles' && method === 'POST') return { profile: { id: 'p' } }
        if (path === 'v1/profiles?includeDeleted=true') return { profiles: [] }
        if (path === 'v1/profiles/p') return { profile: { revision: state.head?.revision ?? 0 }, revision: state.head }
        if (path === 'v1/profiles/p/revisions/1') return { revision: { revision: 1, schemaVersion: 1, data: make('initial') } }
        if (path === 'v1/profiles/p/revisions' && method === 'PUT') {
            uploads.push(structuredClone(body))
            state.onUpload?.()
            const next = revision(body.data)
            if (body.baseRevision !== (state.head?.revision ?? 0)) {
                conflicts.push(next)
                throw Object.assign(new Error('conflict'), { code: 'PROFILE_CONFLICT', revision: next })
            }
            state.head = next
            return { revision: next }
        }
        throw new Error('unexpected ' + path)
    }
    const storage = {
        getItem: async key => structuredClone(store.get(key)),
        setItem: async (key, value) => store.set(key, structuredClone(value)),
        subscribeMutations: callback => { notify = callback; return () => { notify = undefined } },
    }
    const create = () => createProfileSync({
        api, storage, currentAccountId: () => account, accountNames: () => ({}), canRestore: () => true,
        capture: async () => structuredClone(state.local),
        restore: async (id, data, entries, guard) => { guard(); if (id === account) state.local = structuredClone(data) },
        createLocal: async (data, entriesFor, guard) => {
            guard()
            state.local = structuredClone(data)
            for (const [key, value] of entriesFor(++account)) await storage.setItem(key, value)
        },
    })
    const h = { state, edit, advance, uploads, conflicts, sync: create(),
        async restart() { h.sync.stop(); h.sync = create(); await h.sync.start() } }
    t.after(() => h.sync.stop())
    await h.sync.start()
    await h.sync.createCurrent()
    return h
}

test('采用云端前备份冲突后的本机修改，两份冲突副本均不上传关闭类别', async t => {
    const h = await connectedAccount(t)
    await h.sync.setSyncSettings({ artifacts: false })
    h.advance({ artifacts: { from: 'server' }, name: 'second device' })
    h.edit({ artifacts: { from: 'private' }, kumi: { changes: 1 } })
    await h.sync.tick()
    assert.equal(h.sync.state.bindings[0].status, 'conflict')
    h.edit({ kumi: { changes: 2 } })
    await h.sync.resolveCurrent('remote')
    assert.deepEqual(h.conflicts.map(row => row.data.artifacts), [{ from: 'server' }, { from: 'server' }])
    assert.deepEqual(h.uploads.at(-1).data.kumi, { changes: 2 })
    assert.notEqual(h.uploads.at(-1).operationId, h.uploads.at(-2).operationId)
    assert.equal(h.state.local.name, 'second device')
    assert.deepEqual(h.state.local.artifacts, { from: 'private' })
})

test('关闭时改动的类别在重启后逐项恢复上传，未开启的类别仍保留两端原值', async t => {
    const h = await connectedAccount(t)
    await h.sync.setSyncSettings({ artifacts: false, characters: false })
    h.edit({ artifacts: { pieces: 3 }, kumi: { groups: 2 } })
    await h.sync.tick()
    assert.deepEqual(h.state.head.data.artifacts, make('initial').artifacts)
    await h.restart()
    await h.sync.setSyncSettings({ characters: false })
    await h.sync.syncCurrent()
    assert.deepEqual(h.state.head.data.artifacts, { pieces: 3 })
    assert.deepEqual(h.state.head.data.kumi, make('initial').kumi)
    assert.deepEqual(h.state.local.kumi, { groups: 2 })
    await h.sync.setSyncSettings({})
    await h.sync.tick()
    assert.deepEqual(h.state.head.data.kumi, { groups: 2 })
    assert.equal(h.sync.state.bindings[0].status, 'synced')
})

test('关闭期间双方都改过库存，开关重启时按原修订提交冲突副本，保留两边', async t => {
    const h = await connectedAccount(t)
    await h.sync.setSyncSettings({ artifacts: false })
    h.edit({ artifacts: { pieces: 3 } })
    await h.sync.tick()
    h.advance({ artifacts: { pieces: 4 }, name: 'second device' })
    await h.sync.tick()
    assert.equal(h.state.local.name, 'second device')
    assert.deepEqual(h.state.local.artifacts, { pieces: 3 })
    await h.sync.setSyncSettings({})
    await h.sync.tick()
    assert.equal(h.sync.state.bindings[0].status, 'conflict')
    assert.deepEqual(h.state.local.artifacts, { pieces: 3 })
    assert.deepEqual(h.state.head.data.artifacts, { pieces: 4 })
    assert.deepEqual(h.conflicts.at(-1).data.artifacts, { pieces: 3 })
    await h.sync.resolveCurrent('local')
    assert.deepEqual(h.state.head.data.artifacts, { pieces: 3 })
})

test('只在云端改过关闭的类别，重新打开时补拉已见过的修订', async t => {
    const h = await connectedAccount(t)
    await h.sync.setSyncSettings({ artifacts: false })
    h.advance({ artifacts: { pieces: 4 } })
    await h.sync.tick()
    assert.deepEqual(h.state.local.artifacts, make('initial').artifacts)
    await h.sync.setSyncSettings({})
    await h.sync.tick()
    assert.deepEqual(h.state.local.artifacts, { pieces: 4 })
    assert.equal(h.uploads.length, 1)
})

test('历史修订只创建独立本地账号，定时检查不覆盖，下载最新档案仍自动跟进', async t => {
    const h = await connectedAccount(t)
    h.advance({ name: 'latest' })
    const snapshot = await h.sync.downloadNew('p', 1)
    assert.equal(h.state.local.name, 'initial')
    await h.restart()
    await h.sync.tick()
    assert.equal(h.sync.state.bindings.some(row => row.localAccountId === snapshot), false)
    assert.equal(h.state.local.name, 'initial')
    const latest = await h.sync.downloadNew('p')
    assert.equal(h.sync.state.bindings.find(row => row.localAccountId === latest).enabled, true)
    assert.equal(h.state.local.name, 'latest')
})

test('新建档案提交应用显示版本和四人轴规则版本，内部类别记录不发给服务端', async t => {
    const h = await connectedAccount(t)
    assert.equal(h.uploads[0].appVersion, pkg.displayVersion)
    assert.equal(h.uploads[0].engineVersion, TEAM_ACTION_RULES_VERSION)
    assert.deepEqual(Object.keys(h.uploads[0]).sort(), ['appVersion', 'baseRevision', 'data', 'deviceId', 'engineVersion', 'operationId', 'schemaVersion'])
})

test('冲突后重新开启原来关闭的类别，采用云端前也保存刚恢复同步的本机改动', async t => {
    const h = await connectedAccount(t)
    await h.sync.setSyncSettings({ artifacts: false })
    h.advance({ artifacts: { pieces: 4 } })
    h.edit({ artifacts: { pieces: 3 } })
    await h.sync.tick()
    assert.deepEqual(h.conflicts[0].data.artifacts, { pieces: 4 })
    await h.sync.setSyncSettings({})
    await h.sync.resolveCurrent('remote')
    assert.deepEqual(h.conflicts.at(-1).data.artifacts, { pieces: 3 })
    assert.deepEqual(h.state.local.artifacts, { pieces: 4 })
})

test('备份冲突副本过程中再次编辑时，本次采用云端不覆盖新改动', async t => {
    const h = await connectedAccount(t)
    h.advance({ name: 'second device' })
    h.edit({ kumi: { changes: 1 } })
    await h.sync.tick()
    h.edit({ kumi: { changes: 2 } })
    h.state.onUpload = () => h.edit({ kumi: { changes: 3 } })
    await assert.rejects(h.sync.resolveCurrent('remote'), { code: 'PROFILE_BUSY' })
    assert.deepEqual(h.state.local.kumi, { changes: 3 })
    assert.deepEqual(h.conflicts.at(-1).data.kumi, { changes: 2 })
    h.state.onUpload = null
    await h.sync.resolveCurrent('remote')
    assert.deepEqual(h.conflicts.at(-1).data.kumi, { changes: 3 })
    assert.equal(h.state.local.name, 'second device')
})

test('重新开启类别后备份断线，重试沿用请求标识和完整内容', async t => {
    const h = await connectedAccount(t)
    await h.sync.setSyncSettings({ artifacts: false })
    h.advance({ artifacts: { pieces: 4 } })
    h.edit({ artifacts: { pieces: 3 } })
    await h.sync.tick()
    await h.sync.setSyncSettings({})
    h.state.onUpload = () => { throw new Error('offline') }
    await assert.rejects(h.sync.resolveCurrent('remote'), /offline/)
    const interrupted = h.uploads.at(-1)
    h.state.onUpload = null
    await h.restart()
    await h.sync.resolveCurrent('remote')
    assert.deepEqual(h.uploads.at(-1), interrupted)
    assert.deepEqual(h.conflicts.at(-1).data.artifacts, { pieces: 3 })
    assert.deepEqual(h.state.local.artifacts, { pieces: 4 })
})
