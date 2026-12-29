import test from 'node:test'
import { execFileSync } from 'node:child_process'
import { createSingleCalculator } from '../src/native/single.mjs'
import { createNativeMarks } from '../src/native/marks.mjs'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import http from 'node:http'
import { createRequire, Module } from 'node:module'
import { fileURLToPath } from 'node:url'
import { goodRosterSnapshot, prepareGoodGear, validateGoodRoster } from '../src/import/good-roster.mjs'
import { createMysConverter } from '../src/import/miyoushe.mjs'
import { characterSummary } from '../src/import/character-summary.mjs'
import { appendBackup, captureBackup, validateBackup } from '../src/store/account-backup.mjs'
import { captureImportState, appendImportRecord, undoImportRecord } from '../src/import/import-history.mjs'
import * as taskLibrary from '../beta-data/team-dps-library.mjs'
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const require = createRequire(path.join(root, 'package.json'))
const ts = require('typescript'), vue = require('vue'), compiler = require('@vue/compiler-sfc')
Object.assign(globalThis, { ref: vue.ref, computed: vue.computed, watch: vue.watch })
const read = p => fs.readFileSync(path.join(root, p), 'utf8')
const meta = name => {
    const s = read('src/assets/_gen_' + name + '.js')
    return JSON.parse(s.slice(s.indexOf('{'), s.lastIndexOf('}') + 1))
}
const artifacts = meta('artifact'), characters = meta('character')
const locale = JSON.parse(read('src/i18n/generated/zh-cn.json'))
const cache = new Map()
function load(file, dependencies = {}) {
    const absolute = path.resolve(root, file)
    if (cache.has(absolute)) return cache.get(absolute).exports
    const m = new Module(absolute)
    cache.set(absolute, m)
    m.filename = absolute
    m.require = spec => {
        if (Object.hasOwn(dependencies, spec)) return dependencies[spec]
        if (spec === '@/utils/preset') return { upgradePresetItem: () => { throw new Error('Unexpected legacy preset') } }
        if (spec === '@/assets/artifacts') return { artifactsData: artifacts }
        if (spec === '@/assets/character') return { characterData: characters }
        if (spec === '@/assets/_gen_artifact') return { __esModule: true, default: artifacts }
        if (spec === '@/i18n/i18n') return { useI18n: () => ({ ta: index => locale[index] }) }
        if (spec === '@/wasm') return {}
        if (!spec.startsWith('.') && !spec.startsWith('@/')) return require(spec)
        const base = spec.startsWith('@/') ? path.join(root, 'src', spec.slice(2)) : path.resolve(path.dirname(absolute), spec)
        const target = [base, base + '.ts', base + '.js', base + '.json'].find(p => fs.existsSync(p) && fs.statSync(p).isFile())
        if (!target) throw new Error('Unresolved import ' + spec)
        return target.endsWith('.json') ? JSON.parse(fs.readFileSync(target, 'utf8')) : load(target)
    }
    const output = ts.transpileModule(fs.readFileSync(absolute, 'utf8'), {
        compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2020, esModuleInterop: true }
    }).outputText
    m._compile(output, absolute)
    return m.exports
}
const { convertGoodArtifacts, exportGoodWarehouse } = load('src/import/good.ts')
const { importMonaJson } = load('src/utils/artifacts.ts')
const { convertArtifact } = load('src/utils/converter.ts')
const store = load('src/store/pinia/artifact.ts').useArtifactStore()
const kumi = load('src/store/pinia/kumi.ts').useKumiStore()
const uid = '999999999'
const rosterStore = load('src/store/pinia/miyoushe.ts').useMiyousheStore()
const presetStore = load('src/store/pinia/preset.ts').usePresetStore()
let expectedUid = uid
const account = {
    useAccountStore: () => ({ currentAccountId: vue.ref(1), reloadGeneration: vue.ref(0), allAccounts: [] }),
    getImportRevision: () => 0,
    commitUidImport(id, name, content, check) {
        check()
        const saved = JSON.parse(JSON.stringify(content))
        assert.equal(saved.miyoushe.boundUid, expectedUid)
        rosterStore.init(saved.miyoushe)
        store.init(saved.artifacts)
        presetStore.presets.value = saved.presets
        if (saved.kumi) kumi.init(saved.kumi)
        return id
    },
}
const catalog = {
    '@/assets/_gen_character': characters, '@/assets/_gen_weapon': meta('weapon'), '@targetFunction': { targetFunctionData: meta('tf') },
}
load('src/import/uid-import-session.js', {
    ...catalog, '@/store/pinia/account': account, '@/store/backend': { allReady() {} },
    '@/components/ui/UiCheckbox.vue': {}, '@/components/ui/UiSelect.vue': {},
})
load('src/import/save-game-snapshot.mjs', {
    ...catalog,
    // GOOD fixtures supply ascension explicitly and need no native HP lookup.
    '@/native/ascension.mjs': { prepareAscensionInference: async () => () => { throw new Error('Unexpected HP inference') } },
})
const taskStorage = new Map()
const taskBackend = { getItem: key => taskStorage.get(key) }
const { importWarehouseFile, isWarehouseFile, undoWarehouseImport } = load('src/import/warehouse-file.js', {
    '@/store/pinia/account': account, '@/store/backend': taskBackend, '../../beta-data/team-dps-library.mjs': taskLibrary
})
const { exportRolePresets } = load('src/import/role-presets.js')
const { restoreCharacterFile } = load('src/import/restore-character-file.mjs', {
    ...catalog, '@/usage-stats/index.mjs': { recordUsage() {} },
})
function reset() { expectedUid = uid; taskStorage.clear(); store.init(null); kumi.init(null); rosterStore.init(null); presetStore.init(null) }
const artifact = (slotKey, mainStatKey, extra = {}) => ({
    setKey: 'GladiatorsFinale', slotKey, mainStatKey, rarity: 5, level: 20,
    substats: [{ key: 'critRate_', value: 7 }, { key: 'eleMas', value: 23 }, { key: 'enerRech_', value: 11.7 }, { key: 'def', value: 19 }],
    location: 'KamisatoAyaka', lock: true, ...extra
})
const good = list => ({ format: 'GOOD', version: 3, source: 'yas-GOODScanner', artifacts: list })
const fixture = () => good([
    artifact('flower', 'hp'),
    artifact('plume', 'atk', { setKey: 'CrimsonWitchOfFlames' }),
    artifact('sands', 'atk_', { setKey: 'NightOfTheSkysUnveiling' }),
    artifact('goblet', 'cryo_dmg_', { setKey: 'SilkenMoonsSerenade' }),
    artifact('circlet', 'critDMG_', { setKey: 'CelestialGift' })
])

const restoreRoles = file => restoreCharacterFile({ name: 'synthetic.json', text: async () => JSON.stringify(file) },
    1, () => {}, { confirm() {} })
const roleFixture = () => ({ ...fixture(), metadata: { uid },
    characters: [{ key: 'KamisatoAyaka', level: 80, ascension: 6, constellation: 3, talent: { auto: 7, skill: 8, burst: 9 } }],
    weapons: [{ key: 'HarbingerOfDawn', level: 80, ascension: 6, refinement: 5, location: 'KamisatoAyaka' }] })
function currentGear() {
    const row = rosterStore.data.value.entries[0], preset = presetStore.getPreset(row.presetName).item
    return characterSummary(row, { preset, characters, weapons: catalog['@/assets/_gen_weapon'], artifacts, locale,
        inventory: store.artifacts.value }).equipped
}

test('旧版 mona-uid 恢复角色、装备、BUFF 和对比历史，重复恢复不增加副本', async () => {
    reset()
    await restoreRoles(roleFixture())
    const data = rosterStore.data.value, entry = data.entries[0]
    const preset = { ...presetStore.getPreset(entry.presetName).item, buffs: [{ name: '合成条件' }] }
    const items = preset.artifactIds.map(id => store.getArtifact(id))
    const pack = JSON.parse(JSON.stringify({ format: 'mona-uid', version: 1, uid,
        snapshot: data.snapshots[uid], characters: [{ entry, preset }], artifacts: items,
        history: [{ id: 'synthetic', key: entry.key, items }] }))
    reset()
    await assert.rejects(restoreRoles({ ...pack, artifacts: [] }), /引用了缺失的装备/)
    assert.equal(rosterStore.data.value.entries.length, 0)
    for (const added of [5, 0]) {
        const result = await restoreRoles(pack)
        assert.equal(result.imported, 1)
        assert.equal(result.added, added)
        assert.equal(result.reused, 5 - added)
        const restored = rosterStore.data.value
        const saved = presetStore.getPreset(restored.entries[0].presetName).item
        assert.deepEqual(saved.buffs, preset.buffs)
        assert.deepEqual(restored.entries[0].artifactIds, saved.artifactIds)
        assert.deepEqual(restored.snapshots[uid], pack.snapshot)
        assert.equal(restored.artifactComparison.history.length, 1)
        assert.deepEqual(restored.artifactComparison.history[0].items.map(a => a.id), saved.artifactIds)
        assert.equal(currentGear().filter(Boolean).length, 5)
        assert.equal(store.artifacts.value.size, 5)
    }
    await undoLatest()
    assert.equal((await undoLatest()).removed, 5)
    assert.equal(rosterStore.data.value.entries.length, 0)
    assert.equal(rosterStore.data.value.artifactComparison.history.length, 0)
})

test('安卓导出测试的 GOOD 文件导入后，四份角色预设各携带五件装备', async () => {
    reset()
    const file = JSON.parse(read('android/app/src/androidTest/assets/synthetic-good.json'))
    expectedUid = file.metadata.uid
    const imported = await restoreRoles(file)
    assert.equal(imported.imported, 4)
    assert.equal(store.artifacts.value.size, 21)
    const roles = exportRolePresets()
    assert.deepEqual(roles.map(row => row.artifacts.length), [5, 5, 5, 5])
    await restoreRoles(roles)
    assert.equal(store.artifacts.value.size, 21)
    reset()
})

test('跨端整账号和角色快照均恢复五件现装，仓库 GOOD 单独导入只补库存', async () => {
    reset()
    await restoreRoles({ ...roleFixture(), source: 'Moongazer' })
    const wire = value => JSON.parse(JSON.stringify(value))
    const data = rosterStore.data.value, presets = presetStore.presets.value, inventory = store.artifacts.value
    const registry = { currentAccountId: 1, allAccounts: [{ id: 1, name: '合成账号' }] }
    const saved = new Map([['mona_accounts', registry], ['mona_account_artifacts_1', store.artifactsByPosition.value],
        ['mona_account_miyoushe_1', data], ['mona_account_presets_1', presets]])
    const backup = wire(await captureBackup(key => saved.get(key), 'test', {}))
    const snapshots = Object.values(data.snapshots)
    const warehouse = wire(exportGoodWarehouse([...inventory.values()]))
    for (const existing of [false, true]) {
        for (const file of [backup, snapshots, warehouse]) {
            reset()
            if (existing) await restoreRoles({ ...roleFixture(), artifacts: [] })
            if (file === backup) {
                const rows = new Map(appendBackup(validateBackup(wire(file)), registry, []))
                store.init(rows.get('mona_account_artifacts_2'))
                presetStore.presets.value = rows.get('mona_account_presets_2')
                rosterStore.init(rows.get('mona_account_miyoushe_2'))
            } else if (file === warehouse) {
                await importWarehouseFile(file, false, false, { prompt: () => ({ value: uid }) })
                assert.equal(store.artifacts.value.size, 5)
                assert.equal(rosterStore.data.value.entries.length, Number(existing))
                if (existing) assert.deepEqual(currentGear(), [])
                continue
            } else await restoreRoles(file)
            assert.equal(store.artifacts.value.size, 5)
            assert.deepEqual(currentGear().map(a => a.position), ['flower', 'feather', 'sand', 'cup', 'head'])
            assert.ok(rosterStore.data.value.entries[0].artifactIds.every(id => store.getArtifact(id)))
        }
    }
})

test('跨端导出角色只携带引用的装备，独立导入或先后导入 GOOD 都能穿回五件', async () => {
    reset()
    await restoreRoles(roleFixture())
    const entry = rosterStore.data.value.entries[0]
    const game = presetStore.getPreset(entry.presetName).item
    const sourceIds = [...game.artifactIds]
    const goodFile = exportGoodWarehouse(currentGear())
    presetStore.createCustom('同一套', game)
    rosterStore.linkCharacterPreset(entry.key, '同一套')
    store.addArtifact({ ...currentGear()[0], level: 12 })
    const file = JSON.parse(JSON.stringify(exportRolePresets()))
    for (const existing of [false, true]) for (const order of ['only', 'before', 'after']) {
        reset()
        if (existing) await restoreRoles({ ...roleFixture(), artifacts: [] })
        const warehouse = () => importWarehouseFile(goodFile, false, false, { prompt: () => ({ value: uid }) })
        if (order === 'before') await warehouse()
        await restoreRoles(file)
        if (order === 'after') await warehouse()
        const ids = rosterStore.data.value.entries[0].artifactIds
        assert.deepEqual(currentGear().map(a => a.position), ['flower', 'feather', 'sand', 'cup', 'head'])
        assert.ok(ids.every(id => !sourceIds.includes(id) && store.getArtifact(id)))
        assert.deepEqual(presetStore.getPreset('同一套').item.artifactIds, ids)
        await restoreRoles(file)
        assert.equal(store.artifacts.value.size, 5)
        assert.deepEqual(rosterStore.data.value.entries[0].artifactIds, ids)
    }
})

test('游戏穿戴和备用预设的两件同词条沙漏分别恢复，共用的四件仍指向同一库存编号', async () => {
    reset()
    await restoreRoles(roleFixture())
    const entry = rosterStore.data.value.entries[0]
    const game = presetStore.getPreset(entry.presetName).item
    const spare = store.addArtifact(currentGear()[2])
    presetStore.createCustom('备用', game)
    presetStore.getPreset('备用').item.artifactIds[2] = spare
    rosterStore.linkCharacterPreset(entry.key, '备用')
    const file = JSON.parse(JSON.stringify(exportRolePresets()))
    reset()
    for (let pass = 0; pass < 2; pass++) {
        await restoreRoles(file)
        const worn = rosterStore.data.value.entries[0].artifactIds
        const extra = presetStore.getPreset('备用').item.artifactIds
        assert.equal(store.artifacts.value.size, 6)
        assert.notEqual(extra[2], worn[2])
        assert.equal(store.getArtifact(extra[2]).position, 'sand')
        assert.deepEqual(extra.filter((_,i) => i !== 2), worn.filter((_,i) => i !== 2))
    }
})

test('跨端旧预设缺失的编号保留手机现装，不把散件猜配到空槽', async () => {
    reset()
    const input = roleFixture()
    input.artifacts = input.artifacts.slice(0, 2)
    await restoreRoles(input)
    const row = rosterStore.data.value.entries[0], [flower] = row.artifactIds
    const legacy = JSON.parse(JSON.stringify(presetStore.allFlat.value))
    legacy[0].item.artifactIds = [901, -1, 903, 904, 905]
    store.addArtifact(convertGoodArtifacts(fixture()).sand[0])
    await restoreRoles(legacy)
    assert.deepEqual(rosterStore.data.value.entries[0].artifactIds, [flower, -1, -1, -1, -1])
    assert.deepEqual(currentGear().map(a => a.position), ['flower'])
})

test('跨端角色文件在写入前检查装备，导入后可撤销且保留手机原有散件', async () => {
    reset()
    await restoreRoles(roleFixture())
    const file = JSON.parse(JSON.stringify(exportRolePresets()))
    reset()
    const phone = store.addArtifact(convertGoodArtifacts(fixture()).flower[0], true)
    const before = contents()
    const broken = structuredClone(file)
    broken[0].artifacts.pop()
    await assert.rejects(restoreRoles(broken), /引用了缺失的装备/)
    assert.equal(contents(), before)
    assert.equal(rosterStore.data.value.entries.length, 0)
    await restoreRoles(file)
    assert.equal(currentGear()[0].id, phone)
    assert.equal(store.getArtifact(phone).omit, true)
    assert.equal((await undoLatest()).removed, 4)
    assert.equal(contents(), before)
    assert.equal(rosterStore.data.value.entries.length, 0)
})

test('GOOD 仓库导入后，游戏中导入收藏夹按角色和部位引用仓库中的圣遗物', async () => {
    reset()
    const raw = { ...fixture(), metadata: { uid } }
    raw.artifacts.push(artifact('flower', 'hp', { location: '' }))
    await importWarehouseFile(raw, false, false)
    const items = kumi.kumisByDirId.value[1]
    assert.deepEqual(items.map(item => item.title), ['神里绫华'])
    assert.deepEqual(items[0].artifactIds.map(id => store.getArtifact(id).position), ['flower', 'feather', 'sand', 'cup', 'head'])
    const group = items[0]
    await importWarehouseFile(raw, false, false)
    assert.deepEqual(kumi.kumisByDirId.value[1], [group])
    const other = { ...good([artifact('plume', 'atk', { location: 'Klee' })]), metadata: { uid } }
    await importWarehouseFile(other, false, false)
    const [ayaka, klee] = kumi.kumisByDirId.value[1]
    assert.deepEqual(ayaka, group)
    assert.equal(klee.title, '可莉')
    assert.deepEqual(klee.artifactIds.map(id => id === null ? null : store.getArtifact(id).position),
        [null, 'feather', null, null, null])
})

test('GOOD 仓库增量扫描保留同人的未扫槽，全量扫描清空缺席槽', async () => {
    for (const backup of [false, true]) {
        reset()
        await importWarehouseFile({ ...fixture(), metadata: { uid } }, false, false)
        const saved = kumi.kumisByDirId.value[1][0].artifactIds.slice()
        const partial = { ...good([artifact('flower', 'hp', { level: 12 })]), metadata: { uid } }
        await importWarehouseFile(partial, false, backup)
        const after = kumi.kumisByDirId.value[1][0].artifactIds.slice()
        assert.notEqual(after[0], saved[0])
        assert.deepEqual(after.slice(1), saved.slice(1))
        await importWarehouseFile(partial, true, false)
        assert.deepEqual(kumi.kumisByDirId.value[1][0].artifactIds, [after[0], null, null, null, null])
        for (const id of saved) assert.equal(!!store.getArtifact(id), backup)
    }
})

test('GOOD 全量重扫时，原穿戴者整组缺席也能清理已消耗的圣遗物并撤销', async () => {
    for (const source of ['Moongazer', 'GGScanner']) for (const location of ['', 'Klee']) {
        reset()
        const scan = artifacts => ({ ...good(artifacts), source, metadata: { uid } })
        const flower = artifact('flower', 'hp', { lock: false })
        const feather = artifact('plume', 'atk', { location })
        await importWarehouseFile(scan([flower, feather]), false, false)
        const groupId = kumi.kumisByDirId.value[1].find(group => group.title === '神里绫华').id
        const old = kumi.itemById(groupId).artifactIds[0]
        await importWarehouseFile(scan([feather]), false, false)
        assert.equal(kumi.itemById(groupId).artifactIds[0], old)
        const result = await importWarehouseFile(scan([feather]), true, false)
        assert.equal(result.removed, 1)
        assert.equal(store.getArtifact(old), undefined)
        assert.equal(kumi.itemById(groupId).artifactIds[0], null)
        assert.equal(rosterStore.data.value.uidArtifactIds[uid].includes(old), false)
        await undoLatest()
        assert.ok(store.getArtifact(old))
        assert.equal(kumi.itemById(groupId).artifactIds[0], old)
    }
})

test('GOOD 缺席角色的旧装仍受备份和手动收藏保护', async () => {
    for (const backup of [false, true]) {
        reset()
        const scan = artifacts => ({ ...good(artifacts), metadata: { uid } })
        const feather = artifact('plume', 'atk', { location: '' })
        await importWarehouseFile(scan([artifact('flower', 'hp'), feather]), false, false)
        const auto = kumi.kumisByDirId.value[1][0]
        const old = auto.artifactIds[0]
        const saved = backup ? auto.id : kumi.addKumi(1, auto.title, auto.artifactIds.slice())
        const result = await importWarehouseFile(scan([feather]), true, backup)
        assert.equal(result.removed, 0)
        assert.ok(store.getArtifact(old))
        assert.equal(kumi.itemById(saved).artifactIds[0], old)
        assert.ok(!kumi.kumisByDirId.value[1].find(group => group.id === auto.id)?.artifactIds.includes(old))
    }
})

test('GOOD 重导只刷新本 UID 的自动组，保留同名手建组，按最终收藏清理旧装', async () => {
    for (const backup of [false, true]) {
        reset()
        const pieces = Object.values(convertGoodArtifacts(fixture())).flat()
        const manual = pieces.map(piece => store.addArtifact(piece))
        const manualId = kumi.createKumi(1, '神里绫华')
        for (const id of manual) kumi.addArtifact(manualId, id)
        const scan = level => ({ ...good([artifact('flower', 'hp', { level })]), metadata: { uid } })
        await importWarehouseFile(scan(12), false, false)
        assert.deepEqual(kumi.itemById(manualId).artifactIds, manual)
        const auto = kumi.kumisByDirId.value[1].find(item => item.id !== manualId)
        const oldFlower = auto.artifactIds[0]
        const result = await importWarehouseFile(scan(16), true, backup)
        const current = kumi.kumisByDirId.value[1].find(item => item.id !== manualId)
        assert.equal(store.getArtifact(current.artifactIds[0]).level, 16)
        assert.deepEqual(kumi.itemById(manualId).artifactIds, manual)
        assert.equal(result.removed, backup ? 0 : 1)
        assert.equal(!!store.getArtifact(oldFlower), backup)
        assert.equal(current.id === auto.id, !backup)
    }
})

test('GOOD 角色导入后，游戏中导入收藏夹与角色预设引用同一套装备', async () => {
    reset()
    const raw = { ...fixture(), metadata: { uid },
        characters: [{ key: 'KamisatoAyaka', level: 80, ascension: 6, constellation: 3, talent: { auto: 7, skill: 8, burst: 9 } }],
        weapons: [{ key: 'HarbingerOfDawn', level: 80, ascension: 6, refinement: 5, location: 'KamisatoAyaka' }] }
    const restore = dialogs => restoreCharacterFile({ name: 'GOOD.json', text: async () => JSON.stringify(raw) }, 1, () => {}, dialogs)
    await restore()
    const row = rosterStore.data.value.entries[0]
    const ids = presetStore.getPreset(row.presetName).item.artifactIds
    assert.equal(ids.filter(id => store.getArtifact(id)).length, 5)
    const saved = () => kumi.kumisByDirId.value[1].map(item => [item.title, item.artifactIds])
    assert.deepEqual(saved(), [['神里绫华', ids]])
    raw.artifacts[0].level = 16
    await restore({ confirm() { throw 'cancel' } })
    assert.deepEqual(saved(), [['神里绫华', ids]])
    await restore({ confirm() {} })
    const changed = presetStore.getPreset(row.presetName).item.artifactIds
    assert.notEqual(changed[0], ids[0])
    assert.deepEqual(saved(), [['神里绫华', changed]])
    for (const piece of raw.artifacts) piece.location = ''
    await restore({ confirm() {} })
    assert.deepEqual(saved(), [['神里绫华', [null, null, null, null, null]]])
})

test('GOOD 同元素旅行者合并重复记录，冲突时按选择导入整条养成，取消不写入', async () => {
    reset()
    const first = { key: 'Traveler', element: 'Cryo', level: 80, ascension: 5, constellation: 1,
        talent: { auto: 2, skill: 3, burst: 4 } }
    const second = { ...first, level: 90, ascension: 6, constellation: 6, talent: { auto: 6, skill: 7, burst: 8 } }
    const raw = { ...good([artifact('flower', 'hp', { location: 'Traveler' })]), metadata: { uid },
        characters: [first, { ...first, element: 'cryo' }, second],
        weapons: [{ key: 'HarbingerOfDawn', level: 80, ascension: 6, refinement: 5, location: 'Traveler' }] }
    const restore = confirm => restoreCharacterFile({ name: 'GOOD.json', text: async () => JSON.stringify(raw) },
        1, () => {}, { prompt: async () => ({ value: '荧' }), confirm })
    assert.equal(await restore(() => { throw 'cancel' }), undefined)
    assert.equal(rosterStore.data.value.entries.length, 0)
    assert.equal(store.artifacts.value.size, 0)
    const result = await restore((message, title, dialog) => {
        assert.equal(title, '荧-冰 有多条记录，请选择要导入的一条')
        const select = message.type().props
        assert.deepEqual(select.options.map(o => o.label), [
            '80 级 · 突破 5 · 1 命 · 基础天赋 2 / 3 / 4',
            '90 级 · 突破 6 · 6 命 · 基础天赋 6 / 7 / 8',
        ])
        assert.equal(dialog.canConfirm(), false)
        select['onUpdate:modelValue'](select.options[1].value)
        assert.equal(dialog.canConfirm(), true)
    })
    assert.equal(result.imported, 1)
    const snapshot = rosterStore.data.value.snapshots[uid]
    assert.equal(snapshot.total, 1)
    const [role] = snapshot.characters
    assert.deepEqual([role.base.level, role.base.promote_level, role.base.actived_constellation_num], [90, 6, 6])
    assert.deepEqual(role.skills.map(s => s.level), [6, 10, 11])
    assert.equal(role.relics.length, 1)
    assert.equal(role.weapon.affix_level, 5)
})

test('望月角色导入按 TravelerAnemo 识别元素，用 Traveler 关联武器和圣遗物', async () => {
    reset()
    const raw = { format: 'GOOD', version: 3, source: 'Moongazer',
        characters: [{ key: 'TravelerAnemo', level: 70, ascension: 4, constellation: 0,
            talent: { auto: 1, skill: 2, burst: 3 } }],
        weapons: [{ key: 'HarbingerOfDawn', level: 80, ascension: 6, refinement: 5, location: 'Traveler', lock: true }],
        artifacts: [artifact('flower', 'hp', { location: 'Traveler' })], materials: { Mora: 123 } }
    const restore = () => restoreCharacterFile({ name: 'GOOD.json', text: async () => JSON.stringify(raw) },
        1, () => {}, { prompt: () => ({ value: answers.shift() }), confirm: assert.fail })
    const answers = [uid, '荧', uid]
    for (let i = 0; i < 2; i++) {
        const result = await restore()
        assert.equal(result.imported, 1)
        const preset = presetStore.getPreset(rosterStore.data.value.entries[0].presetName).item
        assert.equal(preset.character.name, 'LumineAnemo')
        assert.equal(preset.weapon.name, 'HarbingerOfDawn')
        assert.equal(store.getArtifact(preset.artifactIds[0]).position, 'flower')
    }
    assert.equal(store.artifacts.value.size, 1)
    assert.deepEqual(answers, [])
})

test('GOOD 相同养成无需选择，旅行者的不同元素分别保存', async () => {
    reset()
    const traveler = { key: 'Traveler', element: 'Geo', level: 70, ascension: 4, constellation: 0,
        talent: { auto: 1, skill: 2, burst: 3 } }
    const ayaka = { ...traveler, key: 'KamisatoAyaka', element: undefined }
    const raw = { format: 'GOOD', version: 3, metadata: { uid },
        characters: [traveler, ayaka, { ...traveler, element: 'Cryo' }, traveler, ayaka] }
    const result = await restoreCharacterFile({ name: 'GOOD.json', text: async () => JSON.stringify(raw) },
        1, () => {}, { prompt: async () => ({ value: '空' }), confirm: assert.fail })
    assert.equal(result.imported, 3)
    assert.deepEqual(rosterStore.data.value.snapshots[uid].characters.map(r => [r.base.id, r.base.element]),
        [[10000005, 'Rock'], [10000002, 'Ice'], [10000005, 'Ice']])
})

test('GOOD 角色导入跳过未穿戴和已穿戴的未知套装，保留受影响的原槽位并更新其他装备', async () => {
    reset()
    const raw = { ...fixture(), metadata: { uid },
        characters: [{ key: 'KamisatoAyaka', level: 80, ascension: 6, constellation: 3, talent: { auto: 7, skill: 8, burst: 9 } }],
        weapons: [{ key: 'HarbingerOfDawn', level: 80, ascension: 6, refinement: 5, location: 'KamisatoAyaka' }] }
    const restore = () => restoreCharacterFile({ name: 'GOOD.json', text: async () => JSON.stringify(raw) }, 1, () => {}, { confirm() {} })
    await restore()
    const ids = () => presetStore.getPreset(rosterStore.data.value.entries[0].presetName).item.artifactIds
    const before = [...ids()]
    raw.artifacts[0].setKey = 'GlacierAndSnowfield'
    raw.artifacts[1].level = 16
    raw.artifacts[2].location = ''
    raw.artifacts.unshift(artifact('circlet', 'critDMG_', { setKey: 'GlacierAndSnowfield', location: '' }))
    const result = await restore()
    assert.equal(result.imported, 1)
    assert.deepEqual(result.warnings, ['GOOD 第 1 件圣遗物：未知套装 GlacierAndSnowfield', 'GOOD 第 2 件圣遗物：未知套装 GlacierAndSnowfield'])
    assert.equal(ids()[0], before[0])
    assert.equal(store.getArtifact(ids()[1]).level, 16)
    assert.ok(!store.getArtifact(ids()[2]))
    assert.deepEqual(ids().slice(3), before.slice(3))
})

test('撤销 GOOD 导入恢复备份前的收藏夹，保留导入后手动修改的套装', async () => {
    for (const edited of [false, true]) {
        reset()
        const old = kumi.addKumi(1, '原来的套装', [null, null, null, null, null])
        await importWarehouseFile({ ...fixture(), metadata: { uid } }, false, true)
        const backup = kumi.dirs.value.find(dir => dir.title.startsWith('游戏中导入-'))
        assert.deepEqual(backup.children, [old])
        const saved = kumi.kumisByDirId.value[1][0]
        if (edited) kumi.rename(saved.id, '玩家修改')
        const data = rosterStore.data.value
        const undone = undoImportRecord(data.importRecords[0].id, {
            data, presets: presetStore.presets.value, inventory: store.artifacts.value, groups: kumi.kumi.value,
            removeArtifact: store.removeArtifact, restoreArtifact: store.restoreArtifact, updateArtifact: store.updateArtifact,
        })
        if (undone.groups) kumi.init(undone.groups)
        assert.equal(store.artifactsCount.value, edited ? 5 : 0)
        assert.deepEqual(kumi.kumisByDirId.value[1].map(item => item.title), [edited ? '玩家修改' : '原来的套装'])
        assert.equal(kumi.dirs.value.length, edited ? 3 : 2)
    }
})

test('the character file picker forwards warehouse exports and keeps GOOD character scans on the roster path', () => {
    const scan = fixture()
    assert.equal(isWarehouseFile({ version: '1', flower: [] }), true)
    assert.equal(isWarehouseFile({ feather: [] }), true)
    assert.equal(isWarehouseFile(scan), true)
    assert.equal(isWarehouseFile({ ...scan, version: 1, characters: [] }), true)
    assert.equal(isWarehouseFile({ ...scan, characters: [{ key: 'Amber' }] }), false)
    assert.equal(isWarehouseFile({ ...scan, artifacts: undefined }), false)
    assert.equal(isWarehouseFile({ role: { uid }, characters: [] }), false)
})

test('GOOD 仅含游戏锁的未穿戴圣遗物跨仓库往返保留锁定状态', async () => {
    const read = raw => importWarehouseFile(raw, false, false, { prompt: () => ({ value: uid }) })
    const save = () => JSON.parse(JSON.stringify(exportGoodWarehouse([...store.artifacts.value.values()])))
    for (const source of ['yas-GOODScanner', 'Moongazer']) for (const lock of [true, false]) {
        reset()
        await read({ format: 'GOOD', version: 3, source,
            artifacts: [artifact('flower', 'hp', { location: '', lock })] })
        const file = save()
        reset()
        await read(file)
        const [piece] = store.artifacts.value.values()
        assert.equal(piece.good?.lock, lock)
        assert.equal(piece.omit, false)
        assert.equal(save().artifacts[0].lock, lock)
    }
})

test('GOOD 角色和仓库导入均保留原穿戴键和游戏锁，重扫卸下并解锁时不改变本地保护', async () => {
    for (const loadRoster of [true, false]) {
        reset()
        const file = roleFixture()
        if (!loadRoster) delete file.characters
        const load = () => loadRoster ? restoreRoles(file) : importWarehouseFile(file, false, false)
        const saved = () => exportGoodWarehouse([...store.artifacts.value.values()]).artifacts
            .map(({ slotKey, location, lock }) => [slotKey, location, lock]).sort()
        await load()
        assert.deepEqual(saved(), file.artifacts.map(a => [a.slotKey, 'KamisatoAyaka', true]).sort())
        const [flower] = store.artifactsByPosition.value.flower
        store.lockArtifact(flower.id)
        file.artifacts[0].location = ''
        file.artifacts[0].lock = false
        await load()
        assert.equal(store.getArtifact(flower.id).omit, true)
        assert.deepEqual(saved(), file.artifacts.map(a => [a.slotKey, a.location, a.lock]).sort())
    }
})

test('望月仓库重导同步穿戴和游戏锁，保留本地锁和初始词条，撤销还原原件', async () => {
    reset()
    const piece = artifact('flower', 'hp', { level: 0, lock: false, totalRolls: 3, astralMark: true, elixirCrafted: false,
        substats: [{ key: 'critRate_', value: 3.9, initialValue: 3.9 }, { key: 'eleMas', value: 23, initialValue: 23 },
            { key: 'def', value: 19, initialValue: 19 }],
        unactivatedSubstats: [{ key: 'enerRech_', value: 6.5, initialValue: 6.5 }] })
    const raw = { format: 'GOOD', version: 3, source: 'Moongazer', artifacts: [piece] }
    const readWarehouse = () => importWarehouseFile(raw, false, false, { prompt: () => ({ value: uid }) })
    const old = artifact('flower', 'hp', { level: 0, location: '', substats: piece.substats.map(({ key, value }) => ({ key, value })) })
    const id = store.addArtifact(convertGoodArtifacts(good([old])).flower[0], true)
    const original = contents()
    const exported = () => JSON.parse(JSON.stringify(exportGoodWarehouse([...store.artifacts.value.values()]))).artifacts
    assert.equal((await readWarehouse()).reused, 1)
    assert.deepEqual(exported(), [piece])
    const roundTrip = JSON.parse(JSON.stringify(exportGoodWarehouse([store.getArtifact(id)])))
    const decoded = convertGoodArtifacts(roundTrip).flower
    assert.deepEqual(exportGoodWarehouse(decoded).artifacts, [piece])
    assert.equal(store.getArtifact(id).omit, true)
    assert.equal(convertArtifact(store.getArtifact(id)).sub_stats.length, 3)
    const changed = { ...piece, location: '', lock: true, astralMark: false, elixirCrafted: true }
    raw.artifacts = [{ ...changed, substats: [...piece.substats, { key: '', value: 0 }] }]
    assert.equal((await readWarehouse()).reused, 1)
    assert.deepEqual(exported(), [changed])
    await undoLatest()
    assert.deepEqual(exported(), [piece])
    await undoLatest()
    assert.equal(contents(), original)
    raw.artifacts[0].substats.at(-1).value = 7
    await assert.rejects(readWarehouse, /副词条无法识别/)
    raw.artifacts = [piece]
    await readWarehouse()
    raw.artifacts = [{ ...piece, level: 1 }]
    assert.equal((await readWarehouse()).added, 1)
    assert.deepEqual(exported().map(a => [a.level, a.location]), [[0, ''], [1, 'KamisatoAyaka']])
})

test('望月角色导入同词条散件和已穿戴件时，导出的初始值和锁定跟随角色实际引用', async () => {
    reset()
    const worn = artifact('flower', 'hp', { totalRolls: 8, astralMark: false, elixirCrafted: true,
        substats: [{ key: 'critRate_', value: 7.8, initialValue: 3.9 }, { key: 'atk_', value: 11.7, initialValue: 5.8 },
            { key: 'eleMas', value: 42, initialValue: 23 }, { key: 'def', value: 42, initialValue: 19 }],
        unactivatedSubstats: [] })
    const spare = { ...worn, location: '', lock: false, elixirCrafted: false,
        substats: worn.substats.map(s => s.key === 'def' ? { ...s, initialValue: 23 } : s) }
    const raw = { format: 'GOOD', version: 3, source: 'Moongazer', artifacts: [worn, spare],
        characters: [{ key: 'KamisatoAyaka', level: 80, ascension: 6, constellation: 3, talent: { auto: 7, skill: 8, burst: 9 } }],
        weapons: [{ key: 'HarbingerOfDawn', level: 80, ascension: 6, refinement: 5, location: 'KamisatoAyaka' }] }
    for (let i = 0; i < 2; i++) {
        await restoreCharacterFile({ name: 'GOOD.json', text: async () => JSON.stringify(raw) },
            1, () => {}, { prompt: () => ({ value: uid }), confirm: assert.fail })
        const id = rosterStore.data.value.entries[0].artifactIds[0]
        assert.equal(store.getArtifact(id).omit, false)
        const items = [...store.artifacts.value.values()].sort((a, b) => Number(b.id === id) - Number(a.id === id))
        assert.deepEqual(exportGoodWarehouse(items).artifacts, [worn, spare])
        raw.artifacts.reverse()
    }
})

test('GOOD v3 warehouse export keeps set aliases, stat units, and a pending fourth substat', () => {
    const scan = fixture()
    scan.artifacts[0] = artifact('flower', 'hp', { level: 0, lock: false, substats: [{ key: 'critRate_', value: 3.9 },
        { key: 'eleMas', value: 23 }, { key: 'def', value: 19 }], unactivatedSubstats: [{ key: 'enerRech_', value: 5.8 }] })
    const imported = convertGoodArtifacts(scan)
    const inventory = Object.values(imported).flat().map((item, id) => ({ ...item, id, contentHash: 'synthetic', omit: id === 0 }))
    const output = JSON.parse(JSON.stringify(exportGoodWarehouse(inventory)))
    assert.deepEqual({ format: output.format, version: output.version, source: output.source }, { format: 'GOOD', version: 3, source: 'MonaArtifact' })
    assert.deepEqual(output.artifacts.map(item => [item.setKey, item.slotKey, item.mainStatKey]), scan.artifacts.map(item => [item.setKey, item.slotKey, item.mainStatKey]))
    assert.deepEqual(output.artifacts.map(item => item.lock), [false, true, true, true, true])
    assert.equal(output.artifacts[0].substats[1].value, 23)
    assert.equal(output.artifacts[0].unactivatedSubstats[0].key, 'enerRech_')
    assert.ok(Math.abs(output.artifacts[0].unactivatedSubstats[0].value - 5.8) < 1e-10)
    assert.ok(output.artifacts.every(item => item.location === 'KamisatoAyaka' && !Object.hasOwn(item, 'id')))
    const decoded = convertGoodArtifacts(output)
    assert.deepEqual(Object.values(decoded).flat().map(item => item.good.lock), [false, true, true, true, true])
    const normalize = inventory => Object.values(inventory).flat().map(({ equip, good, normalTags, unactivatedTags, ...item }) => ({
        ...item, normalTags: normalTags.map(stat => [stat.name, stat.value.toFixed(10)]),
        unactivatedTags: unactivatedTags.map(stat => [stat.name, stat.value.toFixed(10)]),
    }))
    assert.deepEqual(normalize(decoded), normalize(imported))
    assert.deepEqual(exportGoodWarehouse([]).artifacts, [])
})

test('GGScanner roster imports linked equipment, preserves partial scans and archives a new character without a weapon', async () => {
    const uid = '999999999'
    const catalog = { characters, artifacts, locale, weapons: meta('weapon'), targets: meta('tf') }
    store.init(null)
    const roster = load('src/store/pinia/miyoushe.ts').useMiyousheStore()
    const presets = load('src/store/pinia/preset.ts').usePresetStore()
    roster.init(null)
    presets.init(null)
    const converter = createMysConverter(catalog)
    const ayaka = { key: 'KamisatoAyaka', level: 80, ascension: 6, constellation: 3, talent: { auto: 7, skill: 8, burst: 9 } }
    const file = { ...good([artifact('flower', 'hp'), artifact('plume', 'atk', {location: ''})]), characters: [ayaka],
        weapons: [{key: 'HarbingerOfDawn', level: 80, ascension: 6, refinement: 5, location: ayaka.key}],
        metadata: {uid, nickname: '合成角色档案'} }
    async function run(input, traveler) {
        const snapshot = await goodRosterSnapshot(input, uid, { catalog, traveler, data: roster.data.value, presets: presets.presets.value,
            inventory: store.artifacts.value, gear: prepareGoodGear(input, convertGoodArtifacts) })
        return roster.importSnapshot(snapshot, converter, '扫描文件', input.artifacts == null)
    }
    assert.equal(validateGoodRoster(file), uid)
    assert.deepEqual([(await run(file)).added, (await run(file)).added], [1, 0])
    const first = roster.data.value.entries[0], item = () => presets.getPreset(first.presetName).item
    const ids = [...item().artifactIds]
    assert.deepEqual([item().character.skill1, item().character.skill2, item().character.skill3], [6, 7, 11])
    assert.equal(item().character.ascend, true)
    assert.equal(item().weapon.refine, 5)
    const partial = {format: 'GOOD', version: 3, characters: [{...ayaka, level: 90}, {...ayaka, key: 'Traveler', element: 'geo'}]}
    assert.equal(validateGoodRoster(partial), '')
    assert.equal((await run(partial, 'Lumine')).imported, 2)
    assert.deepEqual(item().artifactIds, ids)
    assert.equal(store.artifacts.value.size, 1)
    assert.equal(item().character.level, 90)
    const archived = roster.data.value.entries.find(e => e.id === 10000007)
    assert.match(archived.error, /武器/)
    assert.equal(archived.presetName, undefined)
    assert.equal(roster.data.value.snapshots[uid].characters.length, 2)
    assert.equal(roster.data.value.snapshots[uid].source, 'good')
    const restored = {...partial, characters: [partial.characters[1]], weapons: [{...file.weapons[0], location: 'Traveler'}]}
    assert.equal((await run(restored, 'Lumine')).imported, 1)
    const traveler = roster.data.value.entries.find(e => e.id === 10000007)
    assert.equal(presets.getPreset(traveler.presetName).item.character.name, 'LumineGeo')
    assert.equal(roster.data.value.entries.length, 2)
    await assert.rejects(goodRosterSnapshot(file, '999999998', {}), /UID/)
    assert.throws(() => validateGoodRoster({...file, characters: []}), /没有角色/)
})
const contents = () => JSON.stringify([...store.artifacts.value.values()])
const groups = () => JSON.stringify(kumi.kumi.value)

test('GOOD main stats, units, aliases and active substats use real Mona metadata', () => {
    const raw = fixture(), before = JSON.stringify(raw)
    raw.artifacts[0].unactivatedSubstats = [{ key: 'critDMG_', value: 7.8 }]
    const converted = convertGoodArtifacts(raw)
    assert.equal(converted.flower[0].mainTag.value, 4780)
    assert.equal(converted.feather[0].mainTag.value, 311)
    assert.equal(converted.sand[0].mainTag.value, .466)
    assert.equal(converted.cup[0].mainTag.value, .466)
    assert.equal(converted.head[0].mainTag.value, .622)
    assert.equal(converted.feather[0].setName, 'crimsonWitch')
    assert.equal(converted.sand[0].setName, 'RealmMirrorNight')
    assert.equal(converted.cup[0].setName, 'SpinMoonSerenade')
    assert.equal(converted.head[0].setName, 'HeavensGift')
    assert.equal(converted.flower[0].equip, '神里绫华')
    converted.flower[0].normalTags.forEach((t, i) => assert.ok(Math.abs(t.value - [.07, 23, .117, 19][i]) < 1e-12))
    assert.equal(converted.flower[0].normalTags.length, 4)
    assert.equal(converted.flower[0].omit, undefined)
    delete raw.artifacts[0].unactivatedSubstats
    assert.equal(JSON.stringify(raw), before)
    const levels = convertGoodArtifacts(good([
        artifact('flower', 'hp', { level: 0 }),
        artifact('plume', 'atk', { rarity: 4, level: 16 }),
        artifact('sands', 'eleMas', { level: 20, substats: [{ key: 'critRate_', value: 7 }] }),
        artifact('circlet', 'critRate_', { rarity: 4, level: 8, substats: [{ key: 'eleMas', value: 23 }] })
    ]))
    assert.equal(levels.flower[0].mainTag.value, 717)
    assert.equal(levels.feather[0].mainTag.value, 232)
    assert.equal(levels.sand[0].mainTag.value, 187)
    assert.equal(levels.head[0].mainTag.value, .137)
    const v1 = fixture(); v1.version = 1; v1.source = 'yas'
    assert.deepEqual(convertGoodArtifacts(v1), converted)
})

test('actual inventory merges, upgrades, preserves omit, and equips partial sets by slot', () => {
    reset()
    const first = importMonaJson(fixture(), false, false)
    assert.deepEqual(first, { skip: 0, upgrade: 0, add: 5, remove: 0 })
    assert.equal(store.artifactsCount.value, 5)
    assert.ok([...store.artifacts.value.values()].every(a => a.omit === false))
    const equipped = kumi.kumisByDirId.value[1][0]
    assert.equal(equipped.title, '神里绫华')
    assert.deepEqual(equipped.artifactIds.map(id => store.getArtifact(id).position), ['flower', 'feather', 'sand', 'cup', 'head'])
    store.lockArtifact(equipped.artifactIds[0])
    const repeated = importMonaJson(fixture(), false, true)
    assert.deepEqual(repeated, { skip: 5, upgrade: 0, add: 0, remove: 0 })
    assert.equal(store.getArtifact(equipped.artifactIds[0]).omit, true)
    reset()
    const low = good([artifact('goblet', 'cryo_dmg_', { level: 0 })])
    importMonaJson(low, false, false)
    const id = [...store.artifacts.value.keys()][0]
    store.lockArtifact(id)
    const upgraded = importMonaJson(good([artifact('goblet', 'cryo_dmg_')]), true, false)
    assert.deepEqual(upgraded, { skip: 0, upgrade: 1, add: 0, remove: 0 })
    assert.equal(store.getArtifact(id).omit, true)
    assert.equal(store.getArtifact(id).mainTag.value, .466)
    assert.deepEqual(kumi.kumisByDirId.value[1][0].artifactIds, [null, null, null, id, null])
    const mona = convertGoodArtifacts(good([artifact('goblet', 'cryo_dmg_')]))
    assert.deepEqual(importMonaJson(mona, false, false), { skip: 1, upgrade: 0, add: 0, remove: 0 })
})

test('omitted, empty, unrelated and unknown GOOD input cannot clear inventory or equipment', () => {
    reset(); importMonaJson(fixture(), false, false)
    const before = contents(), saved = groups()
    const unsupported = good([artifact('circlet', 'critDMG_', { setKey: 'GlacierAndSnowfield', rarity: 4, level: 0 })])
    const invalid = [
        { format: 'GOOD', version: 3, characters: [{ key: 'Mona' }] },
        { format: 'GOOD', version: 3, weapons: [{ key: 'DullBlade' }] },
        good([]), { flower: [], feather: [], sand: [], cup: [], head: [] },
        { format: 'HSR-Scanner', version: 4, relics: [] }, unsupported
    ]
    for (const input of invalid) {
        assert.throws(() => importMonaJson(input, true, false), /artifacts|没有可导入|未知套装/)
        assert.equal(contents(), before); assert.equal(groups(), saved)
    }
})

test('mixed GOOD input imports past an unrecognized piece and preserves existing inventory and equipment', () => {
    reset()
    importMonaJson(good([artifact('flower', 'hp')]), false, false)
    const previousId = [...store.artifacts.value.keys()][0]
    const saved = groups()
    const raw = good([
        artifact('plume', 'atk'),
        artifact('circlet', 'critDMG_', { setKey: 'GlacierAndSnowfield', rarity: 4, level: 0 }),
        artifact('flower', 'critDMG_'),
        artifact('sands', 'atk_', { level: 21 }),
        artifact('circlet', 'critRate_', { substats: [{ key: 'cryo_dmg_', value: 5 }] }),
        artifact('goblet', 'cryo_dmg_')
    ])
    const result = importMonaJson(raw, true, false)
    assert.equal(result.add, 2)
    assert.equal(result.remove, 0)
    assert.deepEqual(result.artifactFailures, [
        'GOOD 第 2 件圣遗物：未知套装 GlacierAndSnowfield',
        'GOOD 第 3 件圣遗物：部位或主词条无法识别 flower / critDMG_',
        'GOOD 第 4 件圣遗物：不支持的星级或等级 5 / 21',
        'GOOD 第 5 件圣遗物：副词条无法识别 cryo_dmg_'
    ])
    assert.deepEqual([...store.artifacts.value.values()].map(a => a.position), ['flower', 'feather', 'cup'])
    assert.ok(store.getArtifact(previousId))
    assert.equal(groups(), saved)
})

test('GOOD warehouse import passes 105 recognized artifacts to the UID save and reports three skipped pieces', async ({ mock }) => {
    reset()
    const warnings = mock.method(console, 'warn', () => {})
    const invalid = artifact('circlet', 'critDMG_', { setKey: 'GlacierAndSnowfield', rarity: 4, level: 0 })
    const raw = { ...good([
        ...Array.from({ length: 64 }, () => artifact('plume', 'atk')),
        invalid, invalid, invalid,
        ...Array.from({ length: 41 }, () => artifact('goblet', 'cryo_dmg_'))
    ]), metadata: { uid } }
    const before = structuredClone(raw)
    const result = await importWarehouseFile(raw, true, false)
    assert.equal(result.added, 105)
    assert.equal(store.artifactsByPosition.value.feather.length, 64)
    assert.equal(store.artifactsByPosition.value.cup.length, 41)
    assert.deepEqual(raw, before)
    assert.equal(result.warning, '已导入 105 件圣遗物，跳过 3 件无法识别的圣遗物。')
    assert.deepEqual(warnings.mock.calls[0].arguments[1],
        [65, 66, 67].map(index => `GOOD 第 ${index} 件圣遗物：未知套装 GlacierAndSnowfield`))
    await assert.rejects(() => importWarehouseFile({ ...raw, artifacts: [invalid] }, true, false), /第 1 件圣遗物.*GlacierAndSnowfield/)
    await assert.rejects(() => importWarehouseFile({ ...raw, artifacts: [] }, true, false), /没有可导入的圣遗物/)
    assert.equal(store.artifactsCount.value, 105)
})

test('imported equipment crosses the native calculator and scoring boundary', { skip: !process.env.KUUTAR_NATIVE_BIN }, async () => {
    reset()
    const input = good(['flower', 'plume', 'sands', 'goblet', 'circlet'].map((slot, i) =>
        artifact(slot, ['hp', 'atk', 'atk_', 'pyro_dmg_', 'critDMG_'][i], { setKey: 'GladiatorsFinale', location: 'Klee' })))
    importMonaJson(input, false, false)
    const equipped = kumi.kumisByDirId.value[1][0].artifactIds.map(id => store.getArtifact(id))
    const request = job => JSON.parse(execFileSync(process.env.KUUTAR_NATIVE_BIN, { input: JSON.stringify(job) }))
    const calc = createSingleCalculator(request)
    const config = {
        character: { name: 'Klee', level: 90, ascend: false, constellation: 0, skill1: 9, skill2: 9, skill3: 9, params: 'NoConfig' },
        weapon: { name: 'MagicGuide', level: 90, ascend: false, refine: 1, params: { MagicGuide: { rate: 0 } } },
        artifacts: equipped.map(convertArtifact), buffs: [],
        skill: { index: 0, config: { Klee: { magus_medal: 0, c4_on_field: false } } }
    }
    const result = await calc.analysis(config, 'None')
    const reference = [
        [4780, 0], [311, 1], [.466, 2], [.466, 3], [.622, 4]
    ].map(([value, i]) => ({ ...equipped[i], mainTag: { ...equipped[i].mainTag, value }, normalTags: [
        { name: 'critical', value: .07 }, { name: 'elementalMastery', value: 23 },
        { name: 'recharge', value: 11.7 / 100 }, { name: 'defendStatic', value: 19 }
    ] }))
    const expected = await calc.analysis({ ...config, artifacts: reference.map(convertArtifact) }, 'None')
    assert.deepEqual(result, expected)
    assert.ok(result.normal.expectation > 0)
    const without = await calc.analysis({ ...config, artifacts: [] }, 'None')
    assert.ok(result.normal.expectation > without.normal.expectation)
    const marks = createNativeMarks(request)
    const context = { name: '可莉', options: { elem: 'pyro' } }
    const score = await marks.build(equipped, context)
    assert.deepEqual(score, await marks.build(reference, context))
    assert.ok(Number.isFinite(score.total)); assert.ok(score.total > 0)
    console.log('合成可莉伤害与评分', result.normal.expectation, score.total)
})

test('actual file reader and page save callback reach shared import and wait for completion', async () => {
    const descriptor = compiler.parse(read('src/pages/ArtifactsPage/ArtifactsPage.vue')).descriptor
    compiler.compileScript(descriptor, { id: 'artifacts' })
    assert.deepEqual(compiler.compileTemplate({ source: descriptor.template.content, filename: 'ArtifactsPage.vue', id: 'artifacts' }).errors, [])
    const toolsSource = read('src/pages/helps/ExportToolPage/ExportToolPage.vue')
    const toolsPage = compiler.parse(toolsSource).descriptor
    compiler.compileScript(toolsPage, { id: 'export-tools' })
    assert.ok(toolsSource.includes('https://github.com/Anyrainel/GOODScanner'))
    reset()
    const upload = compiler.parse(read('src/components/misc/ImportBlock.vue')).descriptor
    const uploadCode = ts.transpileModule(upload.scriptSetup.content.replace(/^import .*$/gm, ''), { compilerOptions: { target: ts.ScriptTarget.ES2020 } }).outputText
    const pageScript = descriptor.scriptSetup.content
    const start = pageScript.indexOf('const showImportDialog')
    const end = pageScript.indexOf('function getArtifactString()', start)
    const pageCode = ts.transpileModule(pageScript.slice(start, end), { compilerOptions: { target: ts.ScriptTarget.ES2020 } }).outputText
    const { chromium } = require('C:/Users/Admin/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright')
    const assets = { '/vue.js': fs.readFileSync(require.resolve('vue/dist/vue.global.js')) }
    const html = '<!doctype html><html><body><div id="app"></div><script src="/vue.js"></script><script>' +
        'const {computed,onActivated,onMounted,ref,shallowRef,watch}=Vue; const useRoute=()=>({path:"/artifacts",query:{}}),useRouter=()=>({}); const ImportBlock={props:["file","accept","disabled"],emits:["update:file"],template:' + JSON.stringify(upload.template.content) + ',setup(props,{emit,expose}){' +
        'return (new Function("computed","ref","defineProps","defineEmits","defineExpose",' + JSON.stringify(uploadCode + '\nreturn {isDragover,handleSelectFile,handleDrop};') + '))(computed,ref,()=>props,()=>emit,expose);}};' +
        'Vue.createApp({components:{ImportBlock},setup(){window.events=[];window.messages=[];const showError=e=>window.messages.push(String(e));const showNotice=message=>window.events.push(message);const artifactPrompt=ref(undefined);' +
        'const presetStore={presets:{value:{}}},useKumiStore=()=>({kumi:{value:[]}}),useMiyousheStore=()=>({data:{value:{}}}),useAccountStore=()=>({currentAccountId:ref(1),reloadGeneration:ref(0)}),pendingWarehouseImport=shallowRef(null),artifactImportContext=()=>null,recordUsage=id=>window.events.push("usage:"+id);' +
        pageCode + ';showImportDialog.value=true;watch(showImportDialog,open=>{if(!open)window.events.push("close")});return {fileUploader,selectedImportFile,handleImportJson};},template:\'<import-block ref="fileUploader" v-model:file="selectedImportFile"/><button @click="handleImportJson">导入</button>\'}).mount("#app");</script></body></html>'
    const server = http.createServer((req, res) => {
        res.setHeader('Content-Type', req.url === '/' ? 'text/html; charset=utf-8' : 'text/javascript')
        res.end(req.url === '/' ? html : assets[req.url] || '')
    })
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
    const browser = await chromium.launch({ executablePath: 'C:/Program Files/Google/Chrome/Application/chrome.exe', headless: true })
    try {
        const page = await browser.newPage()
        const errors = []; page.on('pageerror', e => errors.push(e.message))
        await page.exposeFunction('importWarehouseFile', async (raw, remove, backup) => {
            await new Promise(resolve => setTimeout(resolve, 50))
            const result = await importWarehouseFile(raw, remove, backup)
            await page.evaluate(() => window.events.push('import-complete'))
            return result
        })
        await page.goto('http://127.0.0.1:' + server.address().port)
        assert.deepEqual(errors, [])
        const raw = { ...fixture(), metadata: { uid } }
        raw.artifacts.splice(1, 0, { ...raw.artifacts[0], setKey: 'GlacierAndSnowfield' })
        await page.locator('input[type=file]').setInputFiles({ name: '任意文件名.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(raw)) })
        await page.getByRole('button', { name: '导入', exact: true }).click()
        await page.waitForFunction(() => window.events.includes('close'))
        assert.deepEqual(await page.evaluate(() => window.events), [
            'import-complete', '已导入 5 件圣遗物，跳过 1 件无法识别的圣遗物。', 'usage:action.artifact-file-import', 'close'
        ])
        assert.deepEqual(await page.evaluate(() => window.messages), [])
        assert.deepEqual(errors, [])
        assert.equal(store.artifactsCount.value, 5)
    } finally { await browser.close(); await new Promise(resolve => server.close(resolve)) }
})

const initialThreeStats = () => artifact('flower', 'hp', {
    level: 0,
    substats: [
        { key: 'critRate_', value: 3.9 },
        { key: 'critDMG_', value: 7.8 },
        { key: 'atk_', value: 5.8 },
    ],
})
const addedFourthStat = () => ({
    ...initialThreeStats(), level: 4,
    substats: [...initialThreeStats().substats, { key: 'enerRech_', value: 6.5 }],
})

test('review: unique three-to-four upgrade preserves ID, lock and saved equipment in GOOD and Mona imports', () => {
    for (const monaFormat of [false, true]) {
        for (const removeNonExisting of [false, true]) {
            reset()
            importMonaJson(good([initialThreeStats()]), false, false)
            const id = [...store.artifacts.value.keys()][0]
            store.lockArtifact(id)
            const savedId = kumi.createKumi(0, '合成原配装')
            kumi.addArtifact(savedId, id)
            const raw = good([addedFourthStat()])
            const incoming = monaFormat ? convertGoodArtifacts(raw) : raw
            if (monaFormat) incoming.flower[0].omit = false
            assert.deepEqual(importMonaJson(incoming, removeNonExisting, false),
                { skip: 0, upgrade: 1, add: 0, remove: 0 })
            assert.equal(store.artifactsCount.value, 1)
            assert.equal(store.getArtifact(id).omit, true)
            assert.equal(store.getArtifact(id).level, 4)
            assert.equal(store.getArtifact(id).mainTag.value, 1530)
            assert.equal(store.getArtifact(id).normalTags.length, 4)
            assert.equal(kumi.itemById(savedId).artifactIds[0], id)
            assert.deepEqual(importMonaJson(incoming, removeNonExisting, false),
                { skip: 1, upgrade: 0, add: 0, remove: 0 })
            const next = addedFourthStat()
            next.level = 8
            next.substats[0].value = 7.8
            assert.deepEqual(importMonaJson(good([next]), removeNonExisting, false),
                { skip: 0, upgrade: 1, add: 0, remove: 0 })
            assert.equal(store.getArtifact(id).omit, true)
            assert.equal(kumi.itemById(savedId).artifactIds[0], id)
        }
    }
})

test('review: ambiguous three-to-four upgrades do not reuse an existing artifact ID', () => {
    reset()
    const initial = convertGoodArtifacts(good([initialThreeStats()])).flower[0]
    const first = store.addArtifact(initial, true)
    const second = store.addArtifact(initial, true)
    assert.deepEqual(importMonaJson(good([addedFourthStat()]), false, false),
        { skip: 0, upgrade: 0, add: 1, remove: 0 })
    assert.equal(store.getArtifact(first).level, 0)
    assert.equal(store.getArtifact(second).level, 0)
    assert.equal(store.getArtifact(first).omit, true)
    assert.equal(store.getArtifact(second).omit, true)

    reset()
    const oldId = store.addArtifact(initial, true)
    const other = addedFourthStat()
    other.substats[3] = { key: 'def', value: 23 }
    assert.deepEqual(importMonaJson(good([addedFourthStat(), other]), false, false),
        { skip: 0, upgrade: 0, add: 2, remove: 0 })
    assert.equal(store.getArtifact(oldId).level, 0)
    assert.equal(store.getArtifact(oldId).omit, true)

    for (const reversed of [false, true]) {
        reset()
        const id = store.addArtifact(initial, true)
        const incoming = [initialThreeStats(), addedFourthStat()]
        if (reversed) incoming.reverse()
        assert.deepEqual(importMonaJson(good(incoming), false, false),
            { skip: 1, upgrade: 0, add: 1, remove: 0 })
        assert.equal(store.getArtifact(id).level, 0)
        assert.equal(store.getArtifact(id).omit, true)
    }
})

const zeroWithFourth = () => ({ ...initialThreeStats(), unactivatedSubstats: [{ key: 'enerRech_', value: 6.5 }] })
test('GOOD +1 至 +3 已知第四条可追加到同一件圣遗物，评分前仍只有三条生效', () => {
    for (const level of [1, 2, 3]) {
        reset()
        importMonaJson(good([{ ...initialThreeStats(), level }]), false, false)
        const id = [...store.artifacts.value.keys()][0]
        importMonaJson(good([{ ...zeroWithFourth(), level }]), false, false)
        const item = store.getArtifact(id)
        assert.equal(item.normalTags.length, 3)
        assert.equal(item.unactivatedTags.length, 1)
        assert.equal(item.unactivatedTags[0].name, 'recharge')
        assert.equal(item.unactivatedTags[0].value, .065)
        assert.equal(convertArtifact(item).sub_stats.length, 3)
    }
})

const previewRecord = () => {
    const a = convertGoodArtifacts(good([zeroWithFourth()])).flower[0]
    return { ...a, level: 4, normalTags: [...a.normalTags, ...a.unactivatedTags], unactivatedTags: [] }
}
test('level-zero: both import orders preserve zero, ID, omit and saved equipment; repeat is stable', () => {
    for (const reverse of [false, true]) for (const remove of [false, true]) {
        reset()
        const zero = good([zeroWithFourth()]), preview = { flower: [previewRecord()] }
        importMonaJson(reverse ? zero : preview, false, false)
        const id = [...store.artifacts.value.keys()][0]
        store.lockArtifact(id)
        const saved = kumi.createKumi(0, '合成保留配装'); kumi.addArtifact(saved, id)
        const result = importMonaJson(reverse ? preview : zero, remove, false)
        assert.equal(result.add, 0); assert.equal(result.remove, 0)
        const a = store.getArtifact(id)
        assert.equal(store.artifactsCount.value, 1); assert.equal(a.level, 0)
        assert.equal(a.mainTag.value, 717); assert.equal(a.normalTags.length, 3)
        assert.equal(a.unactivatedTags.length, 1); assert.equal(a.omit, true)
        assert.equal(convertArtifact(a).sub_stats.length, 3)
        assert.equal(kumi.itemById(saved).artifactIds[0], id)
        assert.equal(importMonaJson(zero, remove, false).add, 0)
        assert.equal(importMonaJson(preview, remove, false).add, 0)
        assert.equal(store.artifactsCount.value, 1); assert.equal(store.getArtifact(id).level, 0)
        // Persistence must retain matching evidence without activating the fourth stat.
        const reloaded = JSON.parse(JSON.stringify({ flower: [...store.artifacts.value.values()] }))
        store.init(reloaded)
        assert.equal(importMonaJson(preview, false, false).add, 0)
        assert.equal(store.getArtifact(id).normalTags.length, 3)
    }
})
test('level-zero: exact four-stat variant matches; real upgrades, differing fourth stats and ambiguity stay distinct', () => {
    reset()
    const zero = convertGoodArtifacts(good([zeroWithFourth()])).flower[0]
    zero.normalTags.push(...zero.unactivatedTags); zero.unactivatedTags = []
    const id = store.addArtifact({ ...zero, level: 4 }, true)
    assert.equal(importMonaJson({ flower: [zero] }, false, false).add, 0)
    assert.equal(store.getArtifact(id).level, 0)
    for (const mutation of [
        a => { a.normalTags[3].value = .058 },
        a => { a.mainTag.value = 1530 },
        a => { a.setName = 'crimsonWitch' },
    ]) {
        reset()
        const old = previewRecord(); mutation(old)
        const oldId = store.addArtifact(old)
        assert.equal(importMonaJson(good([zeroWithFourth()]), false, false).add, 1)
        assert.equal(store.getArtifact(oldId).level, 4)
    }
    reset()
    importMonaJson(good([initialThreeStats()]), false, false) // No fourth-stat evidence.
    assert.equal(importMonaJson({ flower: [previewRecord()] }, false, false).add, 1)
    assert.equal([...store.artifacts.value.values()][0].level, 0)
    reset()
    store.addArtifact(previewRecord()); store.addArtifact(previewRecord())
    assert.equal(importMonaJson(good([zeroWithFourth()]), false, false).add, 1)
    assert.equal(store.artifactsCount.value, 3)
    reset()
    importMonaJson(good([zeroWithFourth()]), false, false)
    const upgrade = importMonaJson(good([addedFourthStat()]), false, false)
    assert.equal(upgrade.upgrade, 1); assert.equal(store.artifactsCount.value, 1)
    assert.equal([...store.artifacts.value.values()][0].mainTag.value, 1530)
})

const { artifactImportContext, confirmedZeroDuplicates } = load('src/import/level-zero-match.cjs')
test('confirmed cleanup: remove only the unreferenced preview and leave saved presets and ownership byte-identical', () => {
    reset()
    const zero = convertGoodArtifacts(good([zeroWithFourth()])).flower[0]
    const zeroId = store.addArtifact(zero), previewId = store.addArtifact(previewRecord())
    const presets = { saved: { item: { artifactIds: [zeroId], targetMode: 'dsl', dslSource: 'result = 1', buffs: [{name:'synthetic'}] } } }
    const data = { entries: [{ uid: '111111111', artifactIds: [zeroId] }], uidArtifactIds: { '111111111': [zeroId, previewId] } }
    const groups = [{ artifactIds: [zeroId] }]
    const before = JSON.stringify({presets, data, groups})
    const context = artifactImportContext(presets, groups, data)
    assert.deepEqual(confirmedZeroDuplicates([...store.artifacts.value.values()], context), [{ removedId: previewId, keptId: zeroId }])
    const result = importMonaJson(good([zeroWithFourth()]), false, false, context)
    assert.equal(result.remove, 1); assert.equal(result.add, 0)
    assert.equal(store.artifactsCount.value, 1)
    assert.equal(store.getArtifact(zeroId).level, 0)
    assert.equal(store.getArtifact(previewId), undefined)
    assert.equal(JSON.stringify({presets, data, groups}), before)
    assert.equal(importMonaJson(good([zeroWithFourth()]), false, false, context).remove, 0)
    assert.equal(importMonaJson({flower:[previewRecord()]}, false, false, context).add, 0)
    assert.equal(store.artifactsCount.value, 1)
})
test('confirmed cleanup: referenced, cross-UID, ambiguous and different-stat equipment is never deleted', () => {
    const zero = {...convertGoodArtifacts(good([zeroWithFourth()])).flower[0], id:10, omit:false}
    const preview = {...previewRecord(), id:20, omit:false}
    for (const [presets, groups, data] of [
        [{saved:{item:{artifactIds:[20]}}},[],{}],
        [{},[{artifactIds:[20]}],{}],
        [{},[],{entries:[{uid:'111111111',artifactIds:[20]}]}],
        [{},[],{artifactComparison:{history:[{items:[{id:20}]}]}}],
        [{},[],{uidArtifactIds:{'111111111':[10],'222222222':[20]}}],
    ]) assert.deepEqual(confirmedZeroDuplicates([zero,preview],artifactImportContext(presets,groups,data)),[])
    const context = artifactImportContext({},[],{})
    for(const items of [
        [zero,preview,{...preview,id:21}],
        [zero,{...preview,omit:true}],
        [{...zero,unactivatedTags:[]},preview],
        [zero,{...preview,normalTags:preview.normalTags.map(t=>({...t,value:t.value+1}))}],
        [zero,{...preview,mainTag:{name:'lifeStatic',value:1530}}],
    ]) assert.deepEqual(confirmedZeroDuplicates(items,context),[])
})

async function undoLatest() {
    const data = rosterStore.data.value
    const record = data.importRecords.find(row => row.status === 'active')
    return undoWarehouseImport(record.id)
}

test('莫娜仓库中的新套装名在重载、重导和 GOOD 往返后仍能识别', async () => {
    reset()
    expectedUid = undefined
    const { flower, feather } = convertGoodArtifacts(fixture())
    const file = { version: '1',
        flower: [{ ...flower[0], setName: 'EpochalAdvent' }],
        feather: [{ ...feather[0], setName: 'EmpyreanSojourn' }] }
    const names = () => [...store.artifacts.value.values()].map(piece => piece.setName).sort()
    const expected = ['empyreanSojourn', 'epochalAdvent']
    await importWarehouseFile(file, false, false)
    assert.deepEqual(names(), expected)
    assert.equal((await importWarehouseFile(file, false, false)).skip, 2)
    assert.equal(file.flower[0].setName, 'EpochalAdvent')
    const exported = exportGoodWarehouse([...store.artifacts.value.values()])
    reset()
    await importWarehouseFile(exported, false, false, { prompt: () => ({ value: uid }) })
    assert.deepEqual(names(), expected)
})

test('旧莫娜文件清理只移除未引用的散件，未绑定 UID 的账号也能完整撤销', async () => {
    reset()
    expectedUid = undefined
    const [flower, feather, sand, cup, head] = Object.values(convertGoodArtifacts(fixture())).flat().map(piece => store.addArtifact(piece))
    const manualId = kumi.addKumi(1, '神里绫华', [flower, null, null, null, null])
    presetStore.addOrOverwrite('手建', { artifactIds: [-1, feather] })
    taskStorage.set(taskLibrary.teamDpsTasksKey(1), { axis: { '': { fields: {
        members: [{ artifactIds: [-1, -1, sand], originalEquipment: { artifactIds: [-1, -1, -1, cup] } }]
    } } } })
    const before = captureImportState(rosterStore.data.value, presetStore.presets.value, store.artifacts.value)
    const file = convertGoodArtifacts(good([artifact('flower', 'hp', { level: 12 })]))
    const result = await importWarehouseFile(file, true, false)
    assert.equal(result.remove, 1)
    assert.equal(store.getArtifact(head), undefined)
    for (const id of [flower, feather, sand, cup]) assert.ok(store.getArtifact(id))
    assert.deepEqual(kumi.itemById(manualId).artifactIds, [flower, null, null, null, null])
    assert.equal(kumi.kumisByDirId.value[1].length, 2)
    assert.equal((await undoLatest()).removed, 1)
    assert.deepEqual(captureImportState(rosterStore.data.value, presetStore.presets.value, store.artifacts.value), before)
    assert.deepEqual(kumi.kumisByDirId.value[1].map(item => item.id), [manualId])
})

test('GOOD 清理和撤销保留多人任务现装、原装和角色搭配的引用', async () => {
    for (const undo of [false, true]) {
        reset()
        const scan = { ...fixture(), metadata: { uid } }
        for (const piece of scan.artifacts) piece.location = ''
        await importWarehouseFile(scan, false, false)
        const [flower, feather, sand, cup, head] = rosterStore.data.value.uidArtifactIds[uid]
        taskStorage.set(taskLibrary.teamDpsTasksKey(1), {
            axis: { [uid]: { fields: { members: [{ artifactIds: [head] }] } } },
            resultsOnly: { [uid]: { output: { results: [] } } }
        })
        taskStorage.set(taskLibrary.teamDpsTaskFieldsKey(1), {
            axis: { [uid]: { members: [{ artifactIds: [flower] }] } },
            fieldsOnly: { [uid]: { members: [{ originalEquipment: { artifactIds: [-1, feather] } }] } }
        })
        rosterStore.data.value.rosterLoadouts = { [uid + ':10000002:Cryo']: {
            original: [-1, -1, sand], draft: [-1, -1, -1, cup], configs: [{ name: '保存', ids: [-1, -1, sand] }]
        } }
        if (undo) await undoLatest()
        else await importWarehouseFile({ ...scan, artifacts: scan.artifacts.slice(0, 1).map(piece => ({ ...piece, level: 16 })) }, true, false)
        for (const id of [flower, feather, sand, cup]) assert.ok(store.getArtifact(id))
        assert.equal(store.getArtifact(head), undefined)
    }
})

test('GOOD 连续撤销原样还原预设时间，保留真正的后续编辑', async ({ mock }) => {
    let now = 1000
    mock.method(Date, 'now', () => ++now)
    for (const edited of [false, true]) {
        reset()
        const raw = { ...fixture(), metadata: { uid },
            characters: [{ key: 'KamisatoAyaka', level: 80, ascension: 6, constellation: 3, talent: { auto: 7, skill: 8, burst: 9 } }],
            weapons: [{ key: 'HarbingerOfDawn', level: 80, ascension: 6, refinement: 5, location: 'KamisatoAyaka' }] }
        const restore = () => restoreCharacterFile({ name: 'GOOD.json', text: async () => JSON.stringify(raw) }, 1, () => {}, { confirm() {} })
        await restore()
        const name = rosterStore.data.value.entries[0].presetName
        const first = JSON.parse(JSON.stringify(presetStore.getPreset(name)))
        raw.characters[0].level = 90
        await restore()
        await undoLatest()
        assert.deepEqual(presetStore.getPreset(name), first)
        if (edited) presetStore.addOrOverwrite(name, { ...first.item, buffs: [{ name: '合成条件' }] })
        await undoLatest()
        assert.equal(!!presetStore.getPreset(name), edited)
        assert.equal(store.artifactsCount.value, edited ? 5 : 0)
    }
})

test('GOOD 全量重导清理同 UID 未引用的重塑前装备，收藏套装和其他 UID 不受影响', async () => {
    reset()
    const byUid = artifacts => ({ ...good(artifacts), metadata: { uid } })
    const { artifacts } = fixture()
    const anotherHead = { ...artifacts[4], level: 16 }
    const anotherFeather = { ...artifacts[1], level: 16 }
    const anotherFlower = { ...artifacts[0], level: 16 }
    await importWarehouseFile(byUid([...artifacts, anotherHead, anotherFeather, anotherFlower]), false, false)
    const items = [...store.artifacts.value.values()]
    const find = (position, level = 20) => items.find(piece => piece.position === position && piece.level === level).id
    const oldFlower = find('flower'), oldFeather = find('feather'), groupSand = find('sand')
    const unchangedCup = find('cup'), oldHead = find('head'), sharedHead = find('head', 16)
    const protectedPreset = find('feather', 16), savedLoadout = find('flower', 16)
    presetStore.addOrOverwrite('排除用预设', { name: '排除用预设', artifactIds: [null, protectedPreset] })
    rosterStore.data.value.rosterLoadouts = { [uid + ':10000021:Pyro']: { configs: [{ name: '保存的配装', ids: [savedLoadout] }] } }
    const groupId = kumi.addKumi(0, '排除用收藏套装', [null, null, groupSand, unchangedCup, null])
    const otherUid = '999999998'
    const otherPiece = store.addArtifact(convertGoodArtifacts(byUid([artifacts[4]])).head[0])
    rosterStore.data.value.uidArtifactIds[otherUid] = [otherPiece, sharedHead]
    const unassigned = store.addArtifact(convertGoodArtifacts(byUid([artifacts[0]])).flower[0])
    const changed = artifacts.slice(0, 2).map(piece => ({ ...piece, substats: [
        { key: 'critRate_', value: 11.7 }, ...piece.substats.slice(1)
    ] }))
    const before = captureImportState(rosterStore.data.value, presetStore.presets.value, store.artifacts.value)
    const result = await importWarehouseFile(byUid([...changed, artifacts[3], artifacts[4]]), true, false)

    assert.deepEqual({ added: result.added, reused: result.reused, removed: result.removed }, { added: 2, reused: 2, removed: 2 })
    for (const id of [oldFlower, oldFeather]) assert.equal(store.getArtifact(id), undefined)
    for (const id of [groupSand, unchangedCup, oldHead, otherPiece, unassigned, sharedHead, protectedPreset, savedLoadout])
        assert.ok(store.getArtifact(id))
    assert.deepEqual(kumi.itemById(groupId).artifactIds, [null, null, groupSand, unchangedCup, null])
    assert.equal(rosterStore.data.value.uidArtifactIds[uid].length, 8)
    assert.deepEqual(rosterStore.data.value.uidArtifactIds[otherUid], [otherPiece, sharedHead])

    const persisted = JSON.parse(JSON.stringify(appendImportRecord(rosterStore.data.value, before,
        presetStore.presets.value, store.artifacts.value, { source: '合成 GOOD', uids: [uid] })))
    const undone = undoImportRecord(persisted.importRecords[0].id, { data: persisted, presets: presetStore.presets.value,
        inventory: store.artifacts.value, addPreset: presetStore.addOrOverwrite, deletePreset: presetStore.deletePreset,
        removeArtifact: store.removeArtifact, restoreArtifact: store.restoreArtifact, updateArtifact: store.updateArtifact })
    assert.equal(undone.removed, 2)
    assert.deepEqual(captureImportState(undone.data, presetStore.presets.value, store.artifacts.value), before)
    assert.ok(store.isHashExists(before.artifacts[oldFlower].contentHash))
})

test('GOOD 增量模式或解析失败时保留目标 UID 未扫描到的装备', async ({ mock }) => {
    mock.method(console, 'warn', () => {})
    for (const removeUnseen of [false, true]) {
        reset()
        const byUid = artifacts => ({ ...good(artifacts), metadata: { uid } })
        const { artifacts } = fixture()
        await importWarehouseFile(byUid(artifacts), false, false)
        const old = [...rosterStore.data.value.uidArtifactIds[uid]]
        const scan = removeUnseen ? [artifacts[0], { ...artifacts[1], level: 21 }] : [artifacts[0]]
        const result = await importWarehouseFile(byUid(scan), removeUnseen, false)
        assert.equal(result.removed, 0)
        assert.ok(old.every(id => store.getArtifact(id)))
        assert.deepEqual(rosterStore.data.value.uidArtifactIds[uid], old)
    }
})

test('GOOD 副词条异常时整批无效不入库，部分有效只追加且不清理旧库存', async ({ mock }) => {
    reset()
    mock.method(console, 'warn', () => {})
    const scan = pieces => importWarehouseFile({ ...good(pieces), metadata: { uid } }, true, true)
    await scan([artifact('plume', 'atk', { location: '' })])
    const [oldId] = store.artifacts.value.keys()
    const invalid = [
        [{ key: 'critRate_', value: 7.8 }, { key: 'critRate_', value: 5.4 }],
        [{ key: 'hp', value: 478 }],
        [{ key: 'enerRech_', value: -10.4 }],
        [{ key: 'def', value: 0 }],
    ].map(substats => artifact('flower', 'hp', { substats }))
    const before = contents()
    await assert.rejects(scan(invalid), error => {
        assert.ok(error instanceof AggregateError)
        assert.equal(error.errors.length, invalid.length)
        assert.match(error.errors[0], /第 1 件.*副词条不能重复/)
        assert.match(error.errors[1], /第 2 件.*与主词条相同/)
        assert.match(error.errors[2], /第 3 件.*必须大于 0/)
        assert.match(error.errors[3], /第 4 件.*必须大于 0/)
        return true
    })
    assert.equal(contents(), before)
    const result = await scan([...invalid, artifact('goblet', 'cryo_dmg_')])
    assert.equal(result.added, 1)
    assert.equal(result.removed, 0)
    assert.equal(store.artifacts.value.size, 2)
    assert.ok(store.getArtifact(oldId))
    assert.match(result.warning, /跳过 4 件/)
})

test('GOOD 未激活词条与已激活词条冲突时按异常件处理，望月空槽不参与校验', () => {
    const piece = zeroWithFourth()
    piece.substats.push({ key: '', value: 0 })
    const file = { ...good([piece]), source: 'Moongazer' }
    const converted = convertGoodArtifacts(file).flower[0]
    assert.equal(converted.normalTags.length, 3)
    assert.equal(converted.unactivatedTags[0].name, 'recharge')
    piece.unactivatedSubstats[0] = { key: 'critRate_', value: 3.9 }
    assert.throws(() => convertGoodArtifacts(file), /第 1 件.*副词条不能重复/)
})
