import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { computed, effectScope, nextTick, onScopeDispose, reactive, ref, shallowRef, watch } from 'vue'
import { CloudGateway } from '../server/cloud.mjs'
import { onlineFeature } from '../server/feature-policy.mjs'
import { requireFeature } from '../src/platform/feature-control.mjs'
import { accountProtection } from '../src/store/account-protection.mjs'
import { isPublicDslPath, withDefaultCloudUrl } from '../server/cloud-config.mjs'
import * as cloudResponse from '../server/cloud-response.mjs'
import { dslDocumentDigest, dslShareId, exportDslDocument, importDslDocument, validateDslDocument } from '../src/algorithms/dsl-library.mjs'
import { generateDsl } from '../src/algorithms/dsl-generator.mjs'

const firstService = 'https://first.example.test'
const secondService = 'https://second.example.test'
const shareId = '10203040-1234-1234-1234-123412341234'
const lisaId = '10203040-1234-1234-1234-123412341235'
const publicPaths = {
    role: 'v1/dsl-catalog/Amber',
    catalog: 'v1/dsl-catalog/manifest',
    batch: 'v1/dsl-catalog/batch?ids=' + shareId,
    link: 'v1/dsl-shares/' + shareId,
}
const document = { name:'合成链接手法', character:'Amber', source:'result = 1', generator:null, weapon:null }
const existing = { ...document, id:'existing', name:'原有手法' }
const reloaded = { ...document, id:'reloaded', name:'重载手法' }
const read = path => readFileSync(new URL('../' + path, import.meta.url), 'utf8')

function gate() {
    let resolve
    const promise = new Promise(done => { resolve = done })
    return { promise, resolve }
}


function load(path, modules, globals = {}) {
    const exports = {}
    const compilerOptions = { module:ts.ModuleKind.CommonJS, target:ts.ScriptTarget.ES2020, esModuleInterop:true }
    runInNewContext(ts.transpileModule(read(path), { compilerOptions }).outputText, {
        exports, require(name) { assert.ok(name in modules, name); return modules[name] },
        crypto, console, ...globals,
    }, { filename:path })
    return exports
}

function createGateway(platform, events, operation, session = {}) {
    let saved = { url:firstService, ...session }
    const storage = new Map()
    const localStorage = { getItem:key => storage.get(key) ?? null, setItem:(key, value) => storage.set(key, value) }
    events.localStorage = localStorage
    const reached = gate()
    const remote = gate()
    const delivery = gate()
    const requests = []
    const catalog = [{id:shareId, document, revision:3}]
    const path = publicPaths[operation]
    async function serve(url, headers) {
        if (session.sessionToken) {
            const profile = url === firstService + '/v1/me'
            if (!profile) assert.equal(url, firstService + '/' + path)
            assert.equal(headers.Authorization, profile ? 'Bearer ' + session.sessionToken : undefined)
            return {error:{code:'UNAUTHORIZED', message:'synthetic 401'}}
        }
        assert.equal(headers.Authorization, undefined)
        const route = url.slice(firstService.length + 1)
        requests.push(route)
        reached.resolve()
        const networkError = await remote.promise
        if (networkError) throw networkError
        if (route === 'v1/dsl-catalog/manifest') {
            const roles = new Map()
            for (const {id, document, revision, digest} of catalog) {
                const character = document.character
                if (!roles.has(character)) roles.set(character, {character, revision, entries:[]})
                if (!id) continue
                roles.get(character).entries.push({id, digest:digest ?? await dslDocumentDigest(document)})
            }
            return {roles:[...roles.values()]}
        }
        if (route.startsWith('v1/dsl-catalog/batch?ids=')) {
            return {entries:route.split('=')[1].split(',').map(id => catalog.find(entry => entry.id === id))}
        }
        assert.equal(url, firstService + '/' + path)
        return { document }
    }
    const status = session.sessionToken ? 401 : 200
    const desktop = new CloudGateway({
        sessionStore:{ get:async () => saved, upsert:async value => { saved=value },
            update:async (_,patch) => { saved={...saved,...patch} } },
        fetcher:async (url, options) => Response.json(await serve(url, options.headers), {status}),
    })
    const { mobileCloudApi } = load('src/platform/cloud-mobile.mjs', {
        '@capacitor/core':{ CapacitorHttp:{ request:async options => ({ status, data:await serve(options.url, options.headers) }) } },
        './native.mjs':{ MonaLocal:{
            readCloudVault:async () => ({ text:JSON.stringify(saved) }),
            writeCloudVault:async ({ text }) => { saved=JSON.parse(text) },
        } },
        '../../server/cookie.mjs':{}, '../../server/cloud-config.mjs':{ isPublicDslPath, withDefaultCloudUrl },
        '../../server/cloud-response.mjs':cloudResponse,
    }, { URL, Error, process: { env: { MONA_UPDATE_VERSION: '8.0.10.2' } } })
    const cloudFor = window => load('src/platform/cloud.mjs', {
        '../../server/feature-policy.mjs':{ onlineFeature },
        './feature-control.mjs':{ requireFeature },
        '../../server/cloud-config.mjs':{ isPublicDslPath },
        '../store/account-protection.mjs':{ accountProtection },
        './native.mjs':{ isNative:platform === 'android' },
        './cloud-mobile.mjs':{ mobileCloudApi:async (...args) => {
            const result = await mobileCloudApi(...args)
            if (args[0] === path) await delivery.promise
            return result
        } },
    }, { window, Event, Error, process: { env: { MONA_UPDATE_VERSION: '8.0.10.2' } }, fetch:async (urlPath, options) => {
        const headers=options.headers, url=headers['X-Mona-Cloud-Url']
        const context=url ? { url:decodeURIComponent(url), userId:headers['X-Mona-Cloud-User'] } : undefined
        const result=await desktop.handle(urlPath.slice('/api/cloud'.length), options.method,
            options.body ? JSON.parse(options.body) : undefined, context, headers['X-Mona-Update-Version'])
        if (urlPath.endsWith(path)) await delivery.promise
        return Response.json(result.data, { status:result.status })
    } })
    const changeServiceFromOutside = () => platform === 'android'
        ? mobileCloudApi('config', 'PUT', { url:secondService })
        : desktop.handle('/config', 'PUT', { url:secondService })
    const otherWindow = new EventTarget()
    otherWindow.localStorage = localStorage
    const changeFromAnotherWindow = () => cloudFor(otherWindow).cloudApi('config', 'PUT', { url:secondService })
    const changeOnlineUser = () => { saved = { ...saved, user:{ id:'other-user' } } }
    return { ...cloudFor(events), changeServiceFromOutside, changeFromAnotherWindow, changeOnlineUser, reached, remote, delivery, requests, catalog }
}

async function fixture(t, platform = 'windows', operation = 'link', nativeRequest = async () => true) {
    const legacy = { loads:0, sources:[] }
    const events = new EventTarget()
    const gateway = createGateway(platform, events, operation)
    const account = { currentAccountId:ref(1), reloadGeneration:ref(0), applyingCloud:ref(false) }
    const calculationState = reactive({active:null})
    const rows = new Map([[1,[existing]],[2,[{ ...existing, id:'other', name:'另一个账号的手法' }]]])
    const queued = gate(), checked = gate(), committed = gate(), allowCheck = gate()
    const beforeWrite = gate(), finishMirror = gate()
    const library = load('src/store/dsl-library.ts', {
        vue:{ref},
        './backend':{
            getItem:async key => rows.get(Number(key.split('_').at(-1))),
            async updateAccountItem(id, key, update, confirmContext) {
                assert.equal(key, 'mona_account_dsl_library_' + id)
                queued.resolve()
                if (confirmContext) {
                    await allowCheck.promise
                    const current = await confirmContext()
                    checked.resolve()
                    if (!current) return { entries:undefined }
                }
                await beforeWrite.promise
                // This is the synchronous read/modify/write callback of the IndexedDB transaction.
                const entries = update(rows.get(id))
                if (entries !== undefined) rows.set(id, entries)
                committed.resolve()
                await finishMirror.promise
                return { entries }
            },
        },
    })
    const notices = []
    const data = {
        vue:{ computed, onActivated() {}, onScopeDispose, reactive, ref, shallowRef, watch },
        '@vueuse/core':{ useMediaQuery:() => ref(false) },
        '@/assets/character':{ characterData:{ Amber:{ name:'Amber', weapon:'Bow' }, Lisa:{name:'Lisa',weapon:'Catalyst'} } },
        '@/assets/weapon':{ weaponByType:{ Bow:[{ name:'TestBow' }] } }, '@/assets/buff':{}, '@/assets/target_function':{},
        '@/i18n/i18n':{ useI18n:() => ({ ta:x => x }) },
        '@/composables/character':{ useCharacter:() => ({ characterName:ref('Amber') }) },
        '@/composables/enemy':{ newEnemyConfig:() => ({}) },
        '@/utils/weapon':{}, '@/utils/common':{ deepCopy:value => JSON.parse(JSON.stringify(value)) },
        '@/import/character-summary.mjs':{ isPickerCharacter:() => true },
        '@/wasm/mona':{ useMona:async () => {
            legacy.loads++
            return { DSLInterface:{ validateSource:source => legacy.sources.push(source) } }
        } },
        '@/native/client.mjs':{ nativeEnabled:() => !!nativeRequest, nativeRequest },
        '@/platform/native.mjs':{ isNative:platform === 'android' },
        '@/store/pinia/account':{ useAccountStore:() => account, accountReady:Promise.resolve() },
        '@/store/calculation-history':{
            calculationState,
            showCalculationNotice:(_, message) => notices.push(message),
            showProgressNotice(message) {
                notices.push(message)
                return { update:text => notices.push(text), close() {} }
            },
        },
        '@/platform/cloud.mjs':{ cloudApi:gateway.cloudApi, cloudContextRevision:gateway.cloudContextRevision }, '@/components/share/content-share.mjs':{},
        '@/store/dsl-library':library, '@/algorithms/dsl-generator.mjs':{ generateDsl },
        '@/algorithms/dsl-library.mjs':{ dslDocumentDigest, dslShareId, importDslDocument, validateDslDocument },
        './default-target-preview':{ defaultTargetPreview:() => ({ hits:[], source:'', language:'Rust' }) },
        '../../../beta-data/dsl-skill-names.json':{ Amber:[], Lisa:[] },
        '../../beta-data/dsl-skill-names.json':{ Amber:[], Lisa:[] },
    }
    const navigator = { onLine:true }
    const globals = { window:events, Error, AbortController, navigator }
    const service = load('src/cloud/dsl-service.ts', data, globals)
    const sync = load('src/cloud/dsl-catalog.ts', {...data, './dsl-service':service}, globals)
    const { useDslManagement } = load('src/pages/dsl-management/useDslManagement.ts', {
        ...data, '@/cloud/dsl-service':service, '@/cloud/dsl-catalog':sync,
    }, globals)
    const scope = effectScope()
    t.after(() => scope.stop())
    const vm = scope.run(useDslManagement)
    await nextTick()
    if (!operation) return {vm, rows, account, legacy, allowCheck, beforeWrite, finishMirror, scope, calculationState,
        navigator, gateway, sync, notices}
    if (operation === 'link') {
        vm.openLinkImport()
        vm.shareLink = firstService + '/s/' + shareId
    }
    const importing = operation === 'catalog' ? vm.updateOnline() : vm.importLink()
    await gateway.reached.promise
    return { ...gateway, vm, account, rows, notices, sync, importing, queued, checked, allowCheck, committed, beforeWrite, finishMirror,
        finishRequest() { gateway.remote.resolve(); gateway.delivery.resolve() },
    }
}

function sourceFile(source) {
    return {text:async () => exportDslDocument({...document, source})}
}

test('Android file import can leave the optimization queue and retry without saving twice', {timeout:3000}, async t => {
    const checking = gate(), validated = gate()
    let count = 0
    const f = await fixture(t, 'android', false, async () => {
        count++
        checking.resolve()
        await validated.promise
    })
    f.calculationState.active = {accountId:2, kind:'single'}
    const file = sourceFile('result = 1')
    const cancelled = f.vm.importFile(file)
    // Let the File.text() promise cross the VM boundary before checking the UI.
    await new Promise(resolve => setImmediate(resolve))
    assert.equal(f.vm.fileValidation, 'waiting')
    f.vm.cancelFileCheck()
    await cancelled
    assert.equal(f.vm.busy, false)
    assert.equal(f.vm.fileValidation, '')
    assert.equal(f.rows.get(1).length, 1)
    const retry = f.vm.importFile(file)
    await new Promise(resolve => setImmediate(resolve))
    assert.equal(f.vm.fileValidation, 'waiting')
    assert.equal(count, 0)
    f.calculationState.active = null
    await checking.promise
    assert.equal(f.vm.fileValidation, 'checking')
    f.allowCheck.resolve()
    f.beforeWrite.resolve()
    f.finishMirror.resolve()
    validated.resolve()
    await retry
    assert.equal(count, 1)
    assert.equal(f.rows.get(1).length, 2)
    assert.equal(f.vm.fileValidation, '')
})

test('file import always validates syntax on native', async t => {
    const source = 'dmg h = Amber.Test\nresult = h.normal.e'
    const calls = []
    const validate = async (request, {signal}) => {
        assert.equal(signal.aborted, false)
        calls.push(structuredClone(request))
        return true
    }
    const f = await fixture(t, 'windows', false, validate)
    f.allowCheck.resolve()
    f.beforeWrite.resolve()
    f.finishMirror.resolve()
    await f.vm.importFile(sourceFile(source))
    assert.equal(f.vm.error, '')
    assert.equal(f.rows.get(1)[1].source, source)
    assert.deepEqual(calls, [{operation:'validate_dsl', source}])
    assert.deepEqual(f.legacy.sources, [])
    assert.equal(f.legacy.loads, 0)
})

test('native DSL errors retain source positions and never write or try the legacy validator', async t => {
    const error = '[dsl] source[1:9] expected expression'
    const f = await fixture(t, 'windows', false, async () => { throw Error(error) })
    await f.vm.importFile(sourceFile('result ='))
    assert.equal(f.vm.error, error)
    assert.equal(f.rows.get(1).length, 1)
    assert.equal(f.legacy.loads, 0)
})

for (const cause of ['reload', 'switch', 'restore', 'dispose']) {
    test('native DSL import cancels pending validation on ' + cause, {timeout:3000}, async t => {
        const pending = gate(), started = gate()
        const f = await fixture(t, 'windows', false, async (_, {signal}) => {
            started.resolve(signal)
            await pending.promise
            return true
        })
        const importing = f.vm.importFile(sourceFile('result = 1'))
        const signal = await started.promise
        if (cause === 'reload') f.account.reloadGeneration.value++
        if (cause === 'switch') f.account.currentAccountId.value = 2
        if (cause === 'restore') f.account.applyingCloud.value = true
        if (cause === 'dispose') f.scope.stop()
        assert.equal(signal.aborted, true)
        pending.resolve()
        await importing
        assert.equal(f.rows.get(1).length, 1)
        assert.equal(f.rows.get(2).length, 1)
        assert.equal(f.vm.error, '')
    })
}

test('editing an available BUFF leaves identical instances in existing named states alone', async t => {
    const {vm} = await fixture(t, 'windows', false)
    const buff = {name: 'BennettQ', config: {BennettQ: {base_atk: 800}}}
    vm.openEdit({...existing, generator: {character: 'Amber', entries: [], states: [
        {name: 'opening', buffs: [buff]}, {name: 'tail', buffs: [structuredClone(buff)]},
    ]}})
    vm.updateBuff(0, {base_atk: 900})

    assert.equal(vm.availableBuffs[0].config.BennettQ.base_atk, 900)
    assert.deepEqual(vm.draft.generator.states.map(state => state.buffs[0].config.BennettQ.base_atk), [800, 800])
})

test('offline startup leaves the local DSL library alone and manual DNS failures retain the cause', async t => {
    const f = await fixture(t, 'android', false)
    f.navigator.onLine = false
    await f.sync.updateOnlineDsl({automatic:true})
    assert.deepEqual(f.gateway.requests, [])
    assert.deepEqual(f.notices, [])

    f.navigator.onLine = true
    const dns = Object.assign(new Error('Unable to resolve host'), {code:'UnknownHostException'})
    f.gateway.remote.resolve(dns)
    await assert.rejects(f.sync.updateOnlineDsl({automatic:true}), error => error.cause === dns)
    assert.deepEqual(f.notices, ['正在检查云端手法更新'])
    const log = t.mock.method(console, 'error', () => {})
    await f.vm.updateOnline()
    assert.equal(f.vm.error, '手法更新失败，请检查网络连接后重试。')
    assert.equal(f.notices.at(-1), f.vm.error)
    assert.ok(log.mock.calls.some(call => call.arguments.includes(dns)))
    assert.deepEqual(f.rows.get(1), [existing])
})

test('one manual check syncs all characters, reuses existing documents and skips a second download', async t => {
    const f = await fixture(t, 'android', 'catalog')
    const simultaneous = f.sync.updateOnlineDsl()
    f.catalog.push({id:lisaId, document:{...document, character:'Lisa'}, revision:1})
    const local = { ...document, id:'online:' + firstService + ':' + shareId, distribution:{service:firstService, revision:2} }
    f.rows.get(1).push(local)
    f.allowCheck.resolve()
    f.beforeWrite.resolve()
    f.finishMirror.resolve()
    f.finishRequest()
    await Promise.all([f.importing, simultaneous])
    assert.equal(f.vm.error, '')
    assert.deepEqual(f.notices, ['正在检查云端手法更新','正在更新云端手法数据库','云端手法数据库已更新'])
    assert.deepEqual(f.requests, ['v1/dsl-catalog/manifest', 'v1/dsl-catalog/batch?ids=' + lisaId])
    assert.equal(f.rows.get(1).length, 3)
    assert.equal(f.rows.get(1).find(entry => entry.id === local.id).distribution.revision, 3)
    f.vm.selectCharacter('Lisa')
    assert.equal(f.vm.entries.length, 1)
    const saved = f.rows.get(1)
    await f.vm.updateOnline()
    assert.equal(f.requests.length, 3)
    assert.equal(f.requests[2], 'v1/dsl-catalog/manifest')
    assert.equal(f.rows.get(1), saved)
    assert.equal(f.notices.at(-1), '云端手法数据库已是最新')
})

test('an inconsistent second batch cannot partially replace the account library', async t => {
    const f = await fixture(t, 'windows', 'catalog')
    for (let i = 1; i < 50; i++) f.catalog.push({id:crypto.randomUUID(), document, revision:3})
    f.catalog.push({id:lisaId, document:{...document, character:'Lisa'}, revision:1, digest:'0'.repeat(64)})
    f.allowCheck.resolve()
    f.beforeWrite.resolve()
    f.finishMirror.resolve()
    f.finishRequest()
    await f.importing
    assert.match(f.vm.error, /清单不一致.*Lisa/)
    assert.equal(f.requests.length, 3)
    assert.match(f.notices.at(-1), /云端手法更新失败/)
    assert.deepEqual(f.rows.get(1), [existing])
})

test('startup sync replaces changed and withdrawn entries only for the current service', async t => {
    const f = await fixture(t, 'windows', 'catalog')
    const other = {...document, id:'online:' + secondService + ':' + shareId, distribution:{service:secondService, revision:1}}
    const old = {...document, source:'result = 2', id:'online:' + firstService + ':' + shareId, distribution:{service:firstService, revision:2}}
    f.rows.get(1).push(other, old, {...old, id:'withdrawn'})
    f.allowCheck.resolve()
    f.beforeWrite.resolve()
    f.finishMirror.resolve()
    f.finishRequest()
    await f.importing
    assert.deepEqual(f.rows.get(1).map(entry => entry.id).join(','), [existing.id,other.id,old.id].join(','))
    assert.equal(f.rows.get(1)[2].source, document.source)
    f.catalog[0] = {id:shareId, document:{...document,source:'result = 4'}, revision:4}
    await f.sync.updateOnlineDsl()
    await nextTick()
    assert.equal(f.vm.entries[2].source, 'result = 4')
    f.catalog[0] = {document, revision:5}
    await f.sync.updateOnlineDsl()
    assert.deepEqual(Array.from(f.rows.get(1), entry => entry.id), [existing.id, other.id])
    assert.equal(f.requests.at(-1), 'v1/dsl-catalog/manifest')
})

test('duplicate manifest IDs fail before downloading or overwriting data', async t => {
    const f = await fixture(t, 'windows', 'catalog')
    f.catalog.push({...f.catalog[0]})
    f.finishRequest()
    await f.importing
    assert.match(f.vm.error, /重复项/)
    assert.deepEqual(f.requests, [publicPaths.catalog])
    assert.deepEqual(f.rows.get(1), [existing])
})

for (const scenario of ['unchanged', 'service while queued', 'online user while queued', 'service in another window after check',
    'account after check', 'same account reload after check']) {
    test('online catalog write: ' + scenario, { timeout:3000 }, async t => {
        const f = await fixture(t, 'windows', 'catalog')
        f.finishRequest()
        await f.queued.promise
        if (scenario === 'service while queued') await f.changeServiceFromOutside()
        if (scenario === 'online user while queued') f.changeOnlineUser()
        f.allowCheck.resolve()
        await f.checked.promise
        if (scenario === 'service in another window after check') await f.changeFromAnotherWindow()
        if (scenario === 'account after check') f.account.currentAccountId.value = 2
        if (scenario === 'same account reload after check') f.account.reloadGeneration.value++
        f.beforeWrite.resolve()
        f.finishMirror.resolve()
        await f.importing
        const count = scenario === 'unchanged' ? 2 : 1
        assert.equal(f.rows.get(1).length, count)
        assert.equal(f.rows.get(2).length, 1)
        assert.equal(f.vm.onlineStatus, scenario === 'unchanged' ? '已更新' : '')
        assert.equal(f.vm.error, '')
    })
}

test('switching to hand-written DSL carries across the latest generated source', async t => {
    const {vm} = await fixture(t, 'windows', false)
    for (const existingEntry of [false, true]) {
        if (existingEntry) vm.openEdit({ ...existing, generator:{ character:'Amber', entries:[] } })
        else vm.openNew()
        vm.draft.generator.entries.push({ token:'Normal11', params:{}, infusion:'None', reaction:'normal',
            value:'e', count:2, weight:1 })
        const latest = generateDsl(vm.draft.generator)
        vm.setEditorMode('source')
        assert.equal(vm.draft.mode, 'source')
        assert.equal(vm.draft.source, latest)
        vm.draft.source = 'result = 42'
        vm.setEditorMode('source')
        assert.equal(vm.draft.source, 'result = 42')
        vm.setEditorMode('generator')
        vm.setEditorMode('source')
        assert.equal(vm.draft.source, 'result = 42')
        vm.setEditorMode('generator')
        vm.draft.generator.entries[0].count = 3
        vm.setEditorMode('source')
        assert.equal(vm.draft.source, generateDsl(vm.draft.generator))
        vm.closeEditor()
    }
})

test('visiting the DSL generator preserves a hand-written draft and its saved source', async t => {
    const {vm, rows, beforeWrite, finishMirror} = await fixture(t, 'windows', false)
    vm.openEdit(existing)
    vm.draft.source = 'result = 42\n'
    vm.setEditorMode('generator')
    vm.setEditorMode('source')
    assert.equal(vm.draft.source, 'result = 42\n')

    vm.setEditorMode('generator')
    beforeWrite.resolve()
    finishMirror.resolve()
    await vm.save()
    assert.equal(rows.get(1)[0].source, 'result = 42\n')
    assert.equal(rows.get(1)[0].generator, null)
})

test('viewing a saved target in the hand-written tab keeps its source account and role', async t => {
    const { useSavedDslTarget } = load('src/pages/NewArtifactPlanPage/useSavedDslTarget.ts', {
        vue: { computed, ref, shallowRef, watch },
        '@/store/dsl-library': { distributedDslRevision:ref(0), listDslEntries: async () => [existing] },
    })
    for (const context of ['role', 'account']) {
        const scope = effectScope()
        t.after(() => scope.stop())
        const options = { open:ref(true), character:ref('Amber'), accountId:ref(1),
            reloadGeneration:ref(0), mode:ref('normal'), source:ref('') }
        const target = scope.run(() => useSavedDslTarget(options))
        target.optimizationTargetTab.value = 'saved'
        await new Promise(setImmediate)
        assert.equal(target.savedTargets.value[0]?.id, existing.id)
        target.selectSavedTarget(existing.id)
        target.optimizationTargetTab.value = 'dsl'
        assert.equal(target.activeSavedTarget.value?.id, existing.id)
        assert.equal(options.source.value, existing.source)
        target.optimizationTargetTab.value = 'saved'
        await new Promise(setImmediate)
        assert.equal(target.savedTargetId.value, existing.id)
        target.optimizationTargetTab.value = 'dsl'
        if (context === 'role') options.character.value = 'Kaeya'
        else options.accountId.value = 2
        assert.equal(target.activeSavedTarget.value, null)
        assert.equal(target.optimizationTargetTab.value, 'normal')
        assert.equal(options.source.value, '')
    }
})

for (const platform of ['windows', 'android']) {
    for (const [operation, publicPath] of Object.entries(publicPaths)) {
        test(platform+' '+operation+' public 401 preserves login and Cookie key until a signed profile request fails', async () => {
            const events = new EventTarget()
            let changes = 0
            events.addEventListener('mona-cloud-context-change',()=>changes++)
            const session = {user:{id:'test'}, sessionToken:'synthetic-token', expiresAt:'2099-01-01',
                cookieKey:{userId:'test', key:'synthetic-key', salt:'test', kdf:'test'}}
            const gateway = createGateway(platform,events,operation,session)
            gateway.delivery.resolve()
            const api = gateway.cloudApi
            const before = await api('config')
            const revision = gateway.cloudContextRevision()
            const unauthorized = error => error.status === 401 && error.message === 'synthetic 401'
            await assert.rejects(api(publicPath,'GET',undefined,{url:firstService,userId:'test'}),unauthorized)
            assert.deepEqual(await api('config'),before)
            assert.equal((await api('cookie-key')).cookieKey.key,session.cookieKey.key)
            assert.equal(gateway.cloudContextRevision(),revision)
            assert.equal(changes,0)
            await assert.rejects(api('v1/me'),unauthorized)
            assert.equal((await api('config')).user,null)
            assert.equal(changes,1)
            assert.notEqual(gateway.cloudContextRevision(),revision)
            await assert.rejects(api('cookie-key'),error=>error.status===401)
        })
    }
    test('link import ignores an old service response after a queued service change on ' + platform, { timeout:3000 }, async t => {
        const f = await fixture(t, platform)
        // A config write from another renderer does not dispatch this page's event.
        const change = f.changeServiceFromOutside()
        f.remote.resolve()
        await change
        assert.equal((await f.cloudApi('config')).url, secondService)
        f.delivery.resolve()
        f.beforeWrite.resolve()
        f.finishMirror.resolve()
        await f.importing
        assert.equal(f.rows.get(1).length, 1)
        assert.equal(f.vm.entries.length, 1)
    })
}

for (const change of ['账号切换', '同账号重载']) {
    test('link import ignores a request spanning ' + change, { timeout:3000 }, async t => {
        const f = await fixture(t)
        if (change === '账号切换') f.account.currentAccountId.value = 2
        else {
            f.rows.set(1, [reloaded])
            f.account.reloadGeneration.value++
        }
        await nextTick()
        f.beforeWrite.resolve()
        f.finishMirror.resolve()
        f.finishRequest()
        await f.importing
        assert.equal(f.rows.get(1).length, 1)
        assert.equal(f.rows.get(2).length, 1)
        assert.equal(f.vm.entries[0].id, change === '账号切换' ? 'other' : reloaded.id)
    })
}

test('a service change invalidates a pending write after the config recheck', { timeout:3000 }, async t => {
    const f = await fixture(t)
    f.finishRequest()
    await f.queued.promise
    await f.cloudApi('config', 'PUT', { url:secondService })
    f.beforeWrite.resolve()
    f.finishMirror.resolve()
    await f.importing
    assert.equal(f.rows.get(1).length, 1)
    assert.equal(f.vm.entries.length, 1)
})

test('a cloud restore in progress invalidates the write even before the reload generation advances', { timeout:3000 }, async t => {
    const f = await fixture(t)
    f.finishRequest()
    await f.queued.promise
    f.account.applyingCloud.value = true
    f.beforeWrite.resolve()
    await f.committed.promise
    f.account.applyingCloud.value = false
    f.finishMirror.resolve()
    await f.importing
    assert.equal(f.rows.get(1).length, 1)
    assert.equal(f.vm.error, '')
})

test('link import revalidates the local generation at the queued write boundary', { timeout:3000 }, async t => {
    const f = await fixture(t)
    f.finishRequest()
    await f.queued.promise
    f.rows.set(1, [reloaded])
    f.account.reloadGeneration.value++
    await nextTick()
    f.beforeWrite.resolve()
    f.finishMirror.resolve()
    await f.importing
    assert.deepEqual(Array.from(f.rows.get(1), entry => entry.id), [reloaded.id])
    assert.equal(f.vm.entries[0].id, reloaded.id)
})

test('late save completion cannot replace the list after a same-account reload', { timeout:3000 }, async t => {
    const f = await fixture(t)
    f.finishRequest()
    f.beforeWrite.resolve()
    await f.committed.promise
    assert.equal(f.rows.get(1).length, 2)
    f.rows.set(1, [reloaded])
    f.account.reloadGeneration.value++
    await nextTick()
    f.finishMirror.resolve()
    await f.importing
    assert.deepEqual(Array.from(f.vm.entries, entry => entry.id), [reloaded.id])
    assert.equal(f.vm.linkImportOpen, true)
})

test('unchanged unsigned context saves the shared hand as a new local entry', { timeout:3000 }, async t => {
    const f = await fixture(t)
    f.finishRequest()
    f.beforeWrite.resolve()
    f.finishMirror.resolve()
    await f.importing
    assert.equal(f.rows.get(1).length, 2)
    assert.equal(f.rows.get(1)[0].id, existing.id)
    assert.equal(f.vm.entries[1].name, document.name)
    assert.equal(f.vm.linkImportOpen, false)
})
