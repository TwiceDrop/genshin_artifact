import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import vm from 'node:vm'
import ts from 'typescript'
import * as vue from 'vue'
import * as importHistory from '../src/import/import-history.mjs'
import * as uidInventory from '../src/import/uid-inventory.mjs'
import { accountGameUid, importDifferences, applyRoleReview } from '../src/import/uid-import-review.mjs'
import { canonicalGameElement, characterSummary, isPickerCharacter } from '../src/import/character-summary.mjs'
import { createMysConverter, mergeEquipped, snapshotRelic, snapshotWeapon } from '../src/import/miyoushe.mjs'
import * as presetWorkflow from '../src/utils/preset-workflow.mjs'
import { equipRosterArtifact, presetForRosterLoadout } from '../src/import/roster-equipment.mjs'
import { gameCharacters } from '../src/import/roster-identities.mjs'

function load(file, modules = {}) {
    const source = fs.readFileSync(new URL('../' + file, import.meta.url), 'utf8')
    const exports = {}
    const options = { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ESNext, esModuleInterop: true }
    vm.runInNewContext(ts.transpileModule(source, {compilerOptions:options}).outputText, {
        exports, require: key => { assert.ok(Object.hasOwn(modules,key),key); return modules[key] },
    })
    return exports
}

function harness() {
    const inventory = { artifacts: vue.ref(new Map()), addArtifact(a) { const id = this.artifacts.value.size; this.artifacts.value.set(id, { ...a, id }); return id } }
    const presets = { presets: vue.ref({}), addOrOverwrite(name, item) { this.presets.value[name] = { name, item } }, getPreset(name) { return this.presets.value[name] } }
    const modules = { '@/import/import-history.mjs': importHistory, '@/import/uid-inventory.mjs': uidInventory, vue, './artifact': { useArtifactStore: () => inventory }, './preset': { usePresetStore: () => presets }, '@/import/miyoushe.mjs': { mergeEquipped } }
    modules['@/import/uid-import-review.mjs'] = { accountGameUid }
    modules['@/import/character-summary.mjs'] = { canonicalGameElement }
    modules['@/utils/preset-workflow.mjs'] = presetWorkflow
    const exports = load('src/store/pinia/miyoushe.ts',modules)
    return { store: exports.useMiyousheStore(), presets, inventory }
}
const converter = { character(raw, uid) {
    if (raw.fail) throw new Error('暂时无法读取')
    return { key: `${uid}:${raw.base.id}:Pyro`, label: '安柏', gear: [{ position: 'flower', setName: 'set', star: 5, level: 20, mainTag: { name: 'lifeStatic', value: 4780 }, normalTags: [{ name: 'critical', value: raw.critical || .1 }] }],
        preset: { name: `米游社 ${uid} · 安柏`, character: { name: 'Amber', level: 90, constellation: 0, params: 'NoConfig' }, weapon: { name: 'Bow', params: 'NoConfig' } } }
} }
const snapshot = (uid, character = { base: { id: 21, element: 'Pyro' } }) => ({ version: 1, source: 'miyoushe', role: { uid, nickname: `测试${uid}` }, characters: character ? [character] : [], importedAt: '2026-09-11T10:00:00Z' })

test('moving an artifact into an empty slot updates both roles and preserves the imported snapshot', () => {
    const { store, inventory, presets } = harness()
    store.importSnapshot(snapshot('111111111'), converter)
    const data = store.data.value, source = data.entries[0]
    const original = JSON.stringify(data.snapshots)
    const target = { key: '111111111:22:Pyro', uid: source.uid }
    data.entries.push(target)
    const piece = inventory.artifacts.value.get(source.artifactIds[0])
    equipRosterArtifact(data, presets, target, 'flower', piece, [])
    assert.equal(target.artifactIds[0], piece.id)
    assert.equal(source.artifactIds[0], -1)
    assert.equal(presets.getPreset(source.presetName).item.artifactIds[0], -1)
    assert.equal(source.equippedArtifacts.length, 0)
    assert.equal(target.equippedArtifacts[0].setName, piece.setName)
    equipRosterArtifact(data, presets, target, 'flower', null, [piece])
    assert.equal(target.equippedArtifacts.length, 0)
    assert.ok(data.uidArtifactIds[source.uid].includes(piece.id))
    assert.equal(inventory.artifacts.value.size, 1)
    assert.equal(JSON.stringify(data.snapshots), original)
})

test('import and refresh two UIDs independently, retain presets, equipment, groups and selection across reload', () => {
    const { store, presets } = harness()
    store.importSnapshot(snapshot('111111111'), converter)
    const first = JSON.stringify(store.data.value.entries[0])
    store.importSnapshot(snapshot('222222222'), converter)
    assert.equal(JSON.stringify(store.data.value.entries[0]), first)
    assert.equal(store.uidGroups.value.length, 2)
    assert.equal(store.selectedUid.value, '222222222')
    store.selectedUid.value = '111111111'
    store.data.value.artifactComparison = { history: [{ key: 'example' }] }
    store.init(JSON.parse(JSON.stringify(store.data.value)))
    assert.equal(store.selectedUid.value, '111111111')
    const second = JSON.stringify(store.data.value.entries.find(e => e.uid === '222222222'))
    store.importSnapshot(snapshot('111111111', { base: { id: 21, element: 'Pyro' }, critical: .2 }), converter)
    assert.equal(JSON.stringify(store.data.value.entries.find(e => e.uid === '222222222')), second)
    assert.equal(Object.keys(presets.presets.value).length, 2)
    assert.equal(store.data.value.artifactComparison.history.length, 1)
    assert.ok(store.data.value.entries.every(e => presets.getPreset(e.presetName)))
})

test('artifact protection lists the current UID and local presets without borrowing roles from another UID', () => {
    const source = fs.readFileSync(new URL('../src/import/role-presets.js', import.meta.url), 'utf8')
    const modules = {
        '@/assets/_gen_character': { default: { Amber: { nameLocale: 'amber' }, Wanderer: { nameLocale: 'wanderer' } } },
        '@/i18n/generated/zh-cn.json': { default: { amber: '安柏', wanderer: '流浪者' } },
        '@/utils/preset-workflow.mjs': presetWorkflow,
        './character-summary.mjs': { isPickerCharacter: () => true },
    }
    const exports = {}
    vm.runInNewContext(ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ESNext } }).outputText, { exports, require: key => modules[key] })
    const first = '111111111', second = '222222222'
    const entries = [
        { uid: first, key: first + ':21:Pyro', presetName: 'first' },
        { uid: second, key: second + ':75:Anemo', presetName: 'second' },
        { uid: '', key: ':21:Pyro', presetName: 'local' },
    ]
    const preset = (name, character, artifactIds, miyousheKey) => ({ name, item: { character: { name: character }, artifactIds, miyousheKey } })
    const presets = {
        first: preset('first', 'Amber', [1], entries[0].key),
        second: preset('second', 'Wanderer', [2], entries[1].key),
        custom: preset('custom', 'Wanderer', [3]),
        local: preset('local', 'Amber', [4]),
    }
    const data = { entries, rosterCharacterPresets: { [entries[1].key]: { names: ['custom'] } } }
    const groups = uid => Array.from(exports.artifactExclusionGroups(data, presets, uid), group => ({
        key: group.key, choices: Array.from(group.choices, choice => choice.key),
    }))
    assert.deepEqual(groups(first), [{ key: entries[0].key, choices: ['current'] }, { key: entries[2].key, choices: ['role:local'] }])
    assert.deepEqual(groups(second), [{ key: entries[1].key, choices: ['current', 'role:custom'] }, { key: entries[2].key, choices: ['role:local'] }])
    assert.deepEqual(groups(''), [{ key: entries[2].key, choices: ['role:local'] }])
})

test('partial or failed sync preserves the previously usable character and frozen game equipment', () => {
    const { store, inventory } = harness()
    store.importSnapshot(snapshot('111111111'), converter)
    const entry = store.data.value.entries[0]
    inventory.artifacts.value.get(entry.artifactIds[0]).normalTags[0].value = .4
    assert.equal(entry.equippedArtifacts[0].normalTags[0].value, .1)
    store.importSnapshot(snapshot('111111111', null), converter)
    assert.ok(store.data.value.entries[0].warning)
    assert.ok(!store.data.value.entries[0].error)
    store.importSnapshot(snapshot('111111111', { base: { id: 21, element: 'Pyro' }, fail: true }), converter)
    assert.ok(store.data.value.entries[0].presetName)
    assert.ok(!store.data.value.entries[0].error)
    assert.equal(store.data.value.entries[0].equippedArtifacts[0].normalTags[0].value, .1)
})

test('older missing-character errors become non-blocking warnings when a valid preset exists', () => {
    const summary = characterSummary({ label: '安柏', error: '本次同步未返回该角色，保留旧数据，请重新同步' }, {
        preset: { character: { name: 'Amber' }, artifactIds: [] }, characters: {}, weapons: {}, artifacts: {}, locale: {}, inventory: new Map(),
    })
    assert.equal(summary.error, '')
    assert.ok(summary.warning)
})

test('refreshing swapped flowers cannot restore only one of their owners', () => {
    const { store, inventory, presets } = harness()
    const uid = '111111111'
    const roles = { 89: '芙宁娜', 87: '那维莱特', 31: '菲谢尔' }
    const convert = { character(raw, uid) {
        const item = converter.character(raw, uid)
        const label = roles[raw.base.id]
        return { ...item, label, preset: { ...item.preset, name: label } }
    } }
    function refresh(values) {
        const characters = [89, 87, 31].map((id, i) => ({ base: { id, element: 'Pyro' }, critical: values[i] }))
        store.importSnapshot({ ...snapshot(uid), characters }, convert)
        return JSON.parse(JSON.stringify({ data: store.data.value, presets: presets.presets.value }))
    }
    const old = refresh([.07, .14, .21]), next = refresh([.14, .07, .28])
    old.inventory = next.inventory = inventory.artifacts.value
    const changes = importDifferences(uid, old, next, { set: s => s })
    const group = changes.find(g => g.roles.some(role => role.label === '芙宁娜'))
    assert.deepEqual(group.roles.map(role => role.label).sort(), ['芙宁娜', '那维莱特'].sort())
    assert.equal(group.transfers.length, 2)
    assert.equal(changes.length, 2)
    const useLatest = { ...structuredClone({ data: next.data, presets: next.presets }), inventory: next.inventory }
    const latestGroups = importDifferences(uid, old, useLatest, { set: s => s })
    applyRoleReview(uid, latestGroups, new Set(), old, useLatest)
    assert.equal(useLatest.presets['那维莱特'].item.artifactIds[0], old.presets['芙宁娜'].item.artifactIds[0])
    assert.equal(useLatest.presets['芙宁娜'].item.artifactIds[0], old.presets['那维莱特'].item.artifactIds[0])
    assert.equal(applyRoleReview(uid, changes, new Set([group]), old, next), 2)
    const id = (state, label) => state.presets[label].item.artifactIds[0]
    assert.notEqual(id(next, '芙宁娜'), id(next, '那维莱特'), '同一朵花出现在两人的游戏内预设')
    for (const label of ['芙宁娜', '那维莱特']) assert.equal(id(next, label), id(old, label))
    assert.notEqual(id(next, '菲谢尔'), id(old, '菲谢尔'))
})

test('a transfer chain is one decision, and keeping it still adds a new wearer and their unrelated equipment', () => {
    const uid = '111111111'
    function state(equipment) {
        const rows = equipment.map((artifactIds, i) => ({ uid, key: uid + ':' + i + ':Pyro', label: '角色' + i,
            presetName: '主预设' + i, artifactIds, equippedArtifacts: [] }))
        const characters = rows.map((row, i) => ({ base: { id: i, element: 'Pyro' },
            relics: row.artifactIds.flatMap((id, slot) => id < 0 ? [] : [{ pos: slot + 1 }]) }))
        const presets = Object.fromEntries(rows.map(row => [row.presetName, { item: { artifactIds: [...row.artifactIds] } }]))
        presets.custom = { item: { artifactIds: [0, 1] } }
        return { data: { entries: rows, snapshots: { [uid]: { characters } } }, presets, inventory: new Map() }
    }
    const old = state([[0], [1]]), next = state([[-1], [0], [1, 2]])
    const groups = importDifferences(uid, old, next, { set: s => s })
    assert.equal(groups.length, 1)
    assert.equal(groups[0].roles.length, 3)
    applyRoleReview(uid, groups, new Set(groups), old, next)
    assert.deepEqual(next.data.entries.map(row => row.artifactIds), [[0], [1], [-1, 2]])
    assert.deepEqual(next.presets['主预设2'].item.artifactIds, [-1, 2])
    assert.deepEqual(next.presets.custom.item.artifactIds, [0, 1])
    assert.deepEqual(next.data.snapshots[uid].characters.find(raw => raw.base.id === 2).relics, [{ pos: 2 }])
})

test('identical inventory copies stay with unchanged wearers regardless of import order', () => {
    const row = converter.character({ base: { id: 21 } }, '111111111')
    const pieces = [0, 1].map(id => ({ ...row.gear[0], id }))
    const newcomers = { ...row, key: 'new' }, unchanged = { ...row, key: 'untouched' }
    const result = mergeEquipped([newcomers, unchanged], pieces, () => assert.fail('两件都已在仓库中'), { untouched: [0] })
    assert.equal(result.equipment.untouched[0], 0)
    assert.equal(result.equipment.new[0], 1)
})

const uid = '999999999'
function meta(name) {
    const text = fs.readFileSync(new URL('../src/assets/_gen_' + name + '.js',import.meta.url),'utf8')
    return JSON.parse(text.slice(text.indexOf('{'),text.lastIndexOf('}')+1))
}
const characters = meta('character'), artifacts = meta('artifact')
const locale = JSON.parse(fs.readFileSync(new URL('../src/i18n/generated/zh-cn.json', import.meta.url),'utf8'))
const catalog = {'@/assets/_gen_character':characters,'@/assets/_gen_weapon':meta('weapon'),
    '@/assets/_gen_artifact':artifacts,'@/i18n/generated/zh-cn.json':locale}
const rosterRoles = [
    ['Anastasya','安娜丝塔夏',10000149,'Ice','RavenBow'],
    ['Danica','达妮卡',10000147,'Electric','DebateClub'],
]

test('安娜丝塔夏、达妮卡手动添加后保留各自的角色编号和预设，重复添加不产生副本', () => {
    const {store:rosterStore} = harness()
    const presetStore = load('src/store/pinia/preset.ts',{
        vue, '@/utils/preset-workflow.mjs':presetWorkflow, './artifact':{}, '@/utils/preset':{},
    }).createPresetStore()
    rosterStore.init({boundUid:uid})
    const weapons = load('src/assets/weapon.js',{'./_gen_weapon':catalog['@/assets/_gen_weapon']})
    const targets = load('src/assets/target_function.js',{'./_gen_tf.js':meta('tf'),'./_gen_character.js':characters})
    const { addManualRosterCharacter } = load('src/import/manual-roster-character.js', {
        ...catalog, './roster-identities.mjs':{gameCharacters}, '@/assets/weapon':weapons, '@targetFunction':targets,
        '@/utils/character':load('src/utils/character.js', {'@asset/character':{characterData:characters}}),
        '@/utils/weapon':load('src/utils/weapon.js', {'@asset/weapon':weapons,'@/assets/character-signature-weapons.json':{}}),
        '@/utils/targetFunction':load('src/utils/targetFunction.js', {'@targetFunction':targets}),
    })
    for (const [name,label,id,element] of rosterRoles) {
        const key = uid + ':' + id + ':' + element
        assert.equal(addManualRosterCharacter(name,rosterStore,presetStore),key)
        assert.equal(addManualRosterCharacter(name,rosterStore,presetStore),key)
        const row = rosterStore.data.value.entries.find(entry=>entry.key===key)
        assert.equal(row.label,label)
        const item = presetStore.getPreset(row.presetName).item
        assert.equal(item.character.name,name)
        assert.equal(item.targetFunction.name,name+'Default')
    }
    assert.equal(rosterStore.data.value.entries.length,2)
})

test('达妮卡、安娜丝塔夏出现在识图候选中，确认后可保存装备、等级和天赋', () => {
    const {store:rosterStore,presets:presetStore} = harness()
    const { rosterChoices, reviewedRole } = load('src/import/roster-screenshot.js', {
        ...catalog, './roster-identities.mjs':{gameCharacters}, './miyoushe.mjs':{snapshotWeapon,snapshotRelic},
        './artifact-screenshot.mjs':{}, '@/utils/converter':{}, '@/native/roster.mjs':{}, '@/constants/artifact':{artifactTags:{},mainStatMap:{},subStats:[]},
    })
    const missing = Object.keys(characters).filter(name=>isPickerCharacter(name) && !rosterChoices.includes(name))
    assert.deepEqual(missing,[], '手动添加支持的角色应能从识图结果中确认')
    const converter = createMysConverter({characters,artifacts,locale,weapons:catalog['@/assets/_gen_weapon'],targets:meta('tf')})
    const rows = rosterRoles.map(([name,label,id,element,weapon])=>{
        const {raw} = reviewedRole({role:{uid,character:name,level:90,constellation:3,talents:[6,8,12],
            weapon,weaponLevel:90,refine:3},drafts:[]})
        assert.ok(rosterChoices.includes(name))
        assert.deepEqual([raw.base.id,raw.base.element,raw.base.name],[id,element,label])
        return raw
    })
    const result = rosterStore.importSnapshot({version:1,role:{uid},source:'screenshot',characters:rows},converter)
    assert.equal(result.imported,2)
    assert.equal(result.rejected,0)
    for (const [name,,id,element,weapon] of rosterRoles) {
        const entry = rosterStore.data.value.entries.find(row=>row.key===uid+':'+id+':'+element)
        const item = presetStore.getPreset(entry.presetName).item
        const c = item.character
        assert.deepEqual([c.name,c.level,c.constellation,c.skill1+1,c.skill2+1,c.skill3+1],[name,90,3,6,8,12])
        assert.deepEqual([item.weapon.name,item.weapon.refine],[weapon,3])
    }
})

test('安娜丝塔夏、达妮卡三命提高爆发、五命提高战技，切回零命还原等级', () => {
    for (const [name] of rosterRoles) {
        const initial = {character:{name,constellation:0,skill1:5,skill2:7,skill3:8}}
        let preset = initial
        for (const [constellation,expected] of [[3,[6,8,12]],[5,[6,11,12]],[3,[6,8,12]],[0,[6,8,9]]]) {
            preset = presetForRosterLoadout(preset,{constellation,ids:[]})
            const c = preset.character
            assert.deepEqual([c.skill1+1,c.skill2+1,c.skill3+1],expected)
        }
        assert.deepEqual(preset.character,initial.character)
    }
})
