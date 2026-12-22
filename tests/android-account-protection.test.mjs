import test from 'node:test'
import assert from 'node:assert/strict'
import { accountProtection, createAccountProtection } from '../src/store/account-protection.mjs'
import { cloudApi } from '../src/platform/cloud.mjs'
import { captureBackup } from '../src/store/account-backup.mjs'

function device() {
    const generations = []
    return {
        generations,
        async read() { return generations.at(-1) || {version:''} },
        async commit({expected, backup, database, recover}) {
            assert.equal(expected, generations.at(-1)?.version ?? '')
            const version = String(generations.length+1)
            generations.push({version, backup, database, recover})
            return {version}
        }
    }
}

async function inventory(pieces, name = 'A', presets = null) {
    const data = new Map([
        ['mona_accounts', {allAccounts:[{id:1,name}],currentAccountId:1}],
        ['mona_account_artifacts_1', {flower:pieces.map(id=>({id}))}],
        ['mona_account_presets_1', presets],
        ['mona_cloud_profiles_v1', {token:'secret'}]
    ])
    return captureBackup(key=>data.get(key), '1.1.0', {})
}

test('Android cold start and reopening distinguish preset names from credential fields', async () => {
    const native = device()
    const presets = { Cookie: { item: {} }, Password: { item: {} } }
    let starts = 0
    for (let i = 0; i < 2; i++) {
        const guard = createAccountProtection()
        await guard.start(native, () => inventory([], 'A', presets), () => { starts++ })
        guard.assertWritable()
    }
    assert.equal(starts, 2)
    assert.deepEqual(JSON.parse(native.generations[0].backup).accounts[0].data.presets, presets)
    await assert.rejects(inventory([], 'A', { Cookie: { item: { password: 'synthetic' } } }), /password/)
    await assert.rejects(inventory([], 'A', { ['__proto__']: { item: {} } }), /__proto__/)
})

test('Android blocks startup, writes and sync on rollback even if account IDs and item counts match', async () => {
    const native = device()
    let starts = 0, current = await inventory([41])
    const open = async () => {
        const guard = createAccountProtection()
        await guard.start(native, async()=>current, ()=>{starts++})
        return guard
    }
    const running = await open()
    current = await inventory([42])
    await running.checkpoint()
    assert.equal(native.generations.length, 2)
    assert.ok(!native.generations[1].backup.includes('secret'))
    current = await inventory([42])
    await open()
    assert.equal(starts, 2)
    assert.equal(native.generations.length, 2)
    current = await inventory([41])
    const blocked = await open()
    assert.equal(starts, 2)
    assert.throws(()=>blocked.assertWritable())
    await assert.rejects(blocked.checkpoint())
    assert.equal(blocked.previous.accounts[0].data.artifacts.flower[0].id,42)
    assert.equal(blocked.current.accounts[0].data.artifacts.flower[0].id,41)
    current = null
    await open()
    assert.equal(starts,2)
    assert.equal(native.generations.length,2)
})

test('manual recovery keeps current IDs, appends distinct new accounts in an independent database and survives reload', async () => {
    const native = device()
    const good = await inventory([56],'saved')
    good.lastAccountId = 8
    await createAccountProtection().start(native,async()=>good,()=>{})
    const original = structuredClone(native.generations[0])
    const old = await inventory([77],'old')
    const guard = createAccountProtection()
    await guard.start(native,async()=>old,()=>assert.fail('must not mount'))
    await guard.recover()
    assert.deepEqual(native.generations[0],original)
    assert.equal(native.generations[1].recover,true)
    assert.equal(old.accounts.length,1)
    const recovered = createAccountProtection()
    let started = false
    await recovered.start(native,()=>assert.fail('must not reopen the damaged WebView DB'),()=>{started=true})
    assert.ok(started)
    assert.deepEqual(recovered.current.accounts.map(a=>[a.id,a.name,a.data.artifacts.flower[0].id]),[[1,'old',77],[9,'saved',56]])
    assert.equal(recovered.current.currentAccountId,9)
    assert.ok(!recovered.database.has('mona_cloud_profiles_v1'))
    await assert.rejects(guard.recover())
})

test('failed native reads and invalid backups keep the readable current export without allowing writes', async () => {
    const web = await inventory([82])
    for (const read of [async()=>{throw new Error('offline')}, async()=>({version:'1',backup:'{'}),
        async()=>({version:'1',error:'bad checksum',backup:JSON.stringify(await inventory([70]))})]) {
        const guard = createAccountProtection()
        await guard.start({read},async()=>web,()=>assert.fail('must not start'))
        assert.throws(()=>guard.assertWritable())
        assert.equal(guard.current, web)
    }
})

test('clear requires a completed export, switches databases and preserves both originals on a damaged backup', async () => {
    const native = device(), web = await inventory([29])
    web.lastAccountId = 17
    const guard = createAccountProtection()
    await guard.start(native,async()=>web,()=>{})
    const original = structuredClone(native.generations[0])
    assert.equal(await guard.clearAfterExport(async()=>({cancelled:true})),false)
    assert.equal(native.generations.length,1)
    await assert.rejects(guard.clearAfterExport(async()=>{throw new Error('disk full')}))
    guard.assertWritable()
    assert.equal(await guard.clearAfterExport(async pack=>{
        assert.deepEqual(pack.accounts, web.accounts)
        return {saved:true}
    }),true)
    assert.throws(()=>guard.assertWritable())
    assert.deepEqual(native.generations[0],original)
    const fresh = createAccountProtection()
    await fresh.start(native,()=>assert.fail('original reopened'),()=>{})
    assert.equal(fresh.blocked,false)
    assert.equal(fresh.current.currentAccountId,18)
    assert.equal(fresh.current.accounts[0].data.artifacts,null)
    native.generations[1].backup = '{'
    const broken = createAccountProtection()
    await broken.start(native,()=>assert.fail('original reopened'),()=>assert.fail('must not mount'))
    assert.equal(broken.current.currentAccountId,18)
    assert.equal(broken.blocked,true)
    assert.equal(native.generations.length,2)
})

test('a missing local account index stops the actual cloud gateway before any upload', async t => {
    const native = device()
    await createAccountProtection().start(native,()=>inventory([41]),()=>{})
    const network = t.mock.method(globalThis, 'fetch', async ()=>assert.fail('upload attempted'))
    await accountProtection.start(native,async()=>null,()=>assert.fail('startup must be blocked'))
    await assert.rejects(cloudApi('v1/profiles', 'PUT', {}), /Account state differs/)
    assert.equal(network.mock.callCount(), 0)
    assert.equal(native.generations.length,1)
})
