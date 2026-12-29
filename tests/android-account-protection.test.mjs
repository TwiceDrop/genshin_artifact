import test from 'node:test'
import assert from 'node:assert/strict'
import { accountProtection, createAccountProtection } from '../src/store/account-protection.mjs'
import { cloudApi } from '../src/platform/cloud.mjs'
import { captureBackup } from '../src/store/account-backup.mjs'
import { androidAccountVault, saveAndroidText } from '../src/platform/android-text.mjs'

test('Android vault and picker transfer large Unicode snapshots in bounded, ordered messages', async () => {
    const limit = 256 * 1024
    const backup = '中'.repeat(limit - 1) + '🌙' + '"\\'.repeat(limit)
    const database = backup + '恢复'
    const files = new Map()
    const plugin = {
        async beginText({ length }) {
            const token = 'file' + files.size
            files.set(token, { length, text: '' })
            return { token }
        },
        async appendText({ token, offset, text }) {
            const file = files.get(token)
            assert.equal(offset, file.text.length)
            assert.ok(text.length <= limit)
            file.text += Buffer.from(text).toString('utf8')
        },
        async discardText({ token }) { files.delete(token) },
        async commit(options) {
            assert.deepEqual(options, { expected:'prior', recover:true, backupToken:'file0', databaseToken:'file1' })
            for (const file of files.values()) assert.equal(file.text.length, file.length)
            return { version:'current' }
        },
        async read() { return { version:'current', backupToken:'file0', databaseToken:'file1' } },
        async readRetained() { return { backupToken:'file0' } },
        async readText({ token, offset }) {
            const file = files.get(token)
            const text = file.text.slice(offset, offset + 100000)
            return { text, done: offset + text.length === file.length }
        },
        async saveFile(options) {
            assert.deepEqual(options, { textToken:'file2', mimeType:'application/json', filename:'合成.json' })
            assert.equal(files.get(options.textToken).text, backup)
            return { saved:true }
        }
    }
    const vault = androidAccountVault(plugin)
    assert.deepEqual(await vault.commit({ expected:'prior', recover:true, backup, database }), { version:'current' })
    assert.deepEqual(await vault.read(), { version:'current', backup, database })
    assert.deepEqual(await vault.readRetained(), { backup })
    assert.deepEqual(await saveAndroidText(plugin, backup, 'application/json', '合成.json'), { saved:true })
    plugin.appendText = async ({ token }) => {
        if (token === 'file4') throw new Error('synthetic interrupted database')
    }
    await assert.rejects(vault.commit({ expected:'current', backup, database }), /interrupted database/)
    assert.deepEqual([...files.keys()], ['file0', 'file1', 'file2'])
})

function device() {
    const generations = []
    let retained
    return {
        generations,
        async read() { return {version:'', ...generations.at(-1), hasRetained:!!retained} },
        async readRetained() { return { backup: retained } },
        async commit({expected, backup, database, recover, retainPrevious}) {
            assert.equal(expected, generations.at(-1)?.version ?? '')
            if (retainPrevious) retained = generations.at(-1).backup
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

test('Android resumes from the current database after an interrupted backup and keeps the old export across restarts', async () => {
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
    const resumed = await open()
    assert.equal(starts, 3)
    resumed.assertWritable()
    assert.equal(resumed.current.accounts[0].data.artifacts.flower[0].id,41)
    assert.equal(JSON.parse(native.generations.at(-1).backup).accounts[0].data.artifacts.flower[0].id,41)
    for (const id of [43,44,45]) {
        current = await inventory([id])
        await resumed.checkpoint()
    }
    const reopened = await open()
    assert.equal(native.generations.length,6)
    assert.equal(reopened.hasRetained,true)
    assert.equal((await reopened.retainedBackup()).accounts[0].data.artifacts.flower[0].id,42)
    current = null
    const missing = await open()
    assert.throws(()=>missing.assertWritable())
    assert.equal(native.generations.length,6)
})

test('a failed backup write leaves the committed web data available for reconciliation on next launch', async () => {
    const native = device()
    const guard = createAccountProtection()
    let web = await inventory([12])
    await guard.start(native,async()=>web,()=>{})
    web = await inventory([13])
    const commit = native.commit
    native.commit = async () => { throw new Error('synthetic write failure') }
    await assert.rejects(guard.checkpoint(), /synthetic write failure/)
    assert.equal(guard.blocked,true)
    native.commit = commit
    const reopened = createAccountProtection()
    await reopened.start(native,async()=>web,()=>{})
    reopened.assertWritable()
    assert.deepEqual(reopened.current.accounts,web.accounts)
    assert.equal((await reopened.retainedBackup()).accounts[0].data.artifacts.flower[0].id,12)
})

test('reconciling a private database preserves local IDs and sync metadata without touching the web database', async () => {
    const native = device()
    const registry = {allAccounts:[{id:7,name:'local'}],currentAccountId:7,lastAccountId:9}
    const database = [['mona_meta',{version:1}],['mona_accounts',registry],['mona_cloud_profiles_v1',{pending:'fixture'}]]
    await native.commit({expected:'',backup:JSON.stringify(await inventory([23])),database:JSON.stringify(database),recover:true})
    for (let i=0;i<2;i++) {
        const guard = createAccountProtection()
        await guard.start(native,()=>assert.fail('unexpected web read'),()=>{})
        guard.assertWritable()
        assert.equal(guard.current.currentAccountId,7)
        assert.deepEqual([...guard.database], database)
        assert.equal((await guard.retainedBackup()).accounts[0].data.artifacts.flower[0].id,23)
    }
    assert.equal(native.generations.length,2)
    assert.deepEqual(JSON.parse(native.generations[1].database),database)
})

test('manual recovery keeps current IDs, appends distinct new accounts in an independent database and survives reload', async () => {
    const native = device()
    const good = await inventory([56],'saved')
    good.lastAccountId = 8
    await createAccountProtection().start(native,async()=>good,()=>{})
    const original = structuredClone(native.generations[0])
    const old = await inventory([77],'old')
    const guard = createAccountProtection()
    native.generations[0].error = 'damaged latest backup, previous readable'
    await guard.start(native,async()=>old,()=>{})
    await guard.recover()
    assert.deepEqual(native.generations[0],{...original,error:'damaged latest backup, previous readable'})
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
        let mounted = false
        await guard.start({read},async()=>web,()=>{mounted=true})
        assert.equal(mounted,true)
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
    await broken.start(native,()=>assert.fail('original reopened'),()=>{})
    assert.equal(broken.current.currentAccountId,18)
    assert.equal(broken.blocked,true)
    assert.equal(native.generations.length,2)
})

test('the cloud gateway resumes on a readable mismatch but never uploads a missing local account index', async t => {
    const native = device()
    await createAccountProtection().start(native,()=>inventory([41]),()=>{})
    const network = t.mock.method(globalThis, 'fetch', async ()=>Response.json({ok:true}))
    await accountProtection.start(native,()=>inventory([42]),()=>{})
    assert.deepEqual(await cloudApi('v1/profiles/fixture/revisions','PUT',{}),{ok:true})
    assert.equal(network.mock.callCount(),1)
    await accountProtection.start(native,async()=>null,()=>{})
    await assert.rejects(cloudApi('v1/profiles', 'PUT', {}), /Account state differs/)
    assert.equal(network.mock.callCount(), 1)
    assert.equal(native.generations.length,2)
})
