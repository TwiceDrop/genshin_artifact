import test from 'node:test'
import assert from 'node:assert/strict'
import { appendBackup, backupCounts, captureBackup, validateBackup } from '../src/store/account-backup.mjs'
import { accountOwnerId } from '../src/store/account-storage.mjs'

function source() {
    return new Map(Object.entries({
        mona_accounts: { currentAccountId: 2, allAccounts: [{ id: 1, name: '同名' }, { id: 2, name: '同名' }] },
        mona_account_artifacts_2: { flower: [{ id: 13 }, { id: 14 }] },
        mona_account_presets_2: { 测试: { item: { character: { level: 88 }, weapon: { level: 80 }, artifactIds: [13] } } },
        mona_account_kumi_2: [{ id: 3, artifactIds: [13] }],
        mona_account_miyoushe_2: { snapshots: { '100000001': {} }, selectedUid: '100000001', entries: [{ uid: '100000002' }],
            uidArtifactIds: { '100000001': [13] }, importRecords: [{ id: 'synthetic' }] },
        mona_account_comparison_settings_2: { mode: 'session' },
        mona_account_team_dps_configurations_2: { entries: [{ key: 5, axis: { timeline: [] } }], nextId: 6, selectedId: 5 },
        mona_account_team_dps_tasks_2: { 5: { '100000001': { fields: { members: [1, 2, 3, 4] }, output: { dps: 411 } } } },
        mona_account_team_dps_task_fields_2: { 5: { '100000001': { members: [1, 2, 3, 4], editingRole: 2 } } },
        mona_account_calculation_history_2: { nextId: 8, entries: [{ id: 7, accountId: 2, kind: 'team', status: 'completed' }] },
        mona_account_calculation_history_2_7: { output: { dps: 411 }, items: { 13: { id: 13 } }, axis: { timeline: [] } },
        mona_cloud_profiles_v1: { sessionToken: 'synthetic-private' }
    }))
}
const capture = records => captureBackup(key => Promise.resolve(records.get(key)), '7.2.05', {})

test('all accounts round-trip with frozen results, axis tasks, inventory, UIDs and internal IDs intact', async () => {
    const original = source(), pack = validateBackup(JSON.parse(JSON.stringify(await capture(original))))
    assert.equal(pack.currentAccountId, 2)
    assert.deepEqual(pack.accounts[1].data.teamDpsTasks[5]['100000001'], {
        fields: { members: [1, 2, 3, 4], editingRole: 2 }, output: { dps: 411 },
    })
    assert.deepEqual(backupCounts(pack.accounts[1]), { uids: 2, artifacts: 2, axes: 1, history: 1 })
    assert.ok(!JSON.stringify(pack).includes('synthetic-private'))
    const target = new Map([['mona_accounts', { currentAccountId: 1, allAccounts: [{ id: 1, name: '同名' }] }],
        ['mona_account_artifacts_1', { flower: [{ id: 13, level: 20 }] }], ['mona_account_calculation_history_8_70', { old: true }]])
    const before = structuredClone(target)
    const entries = appendBackup(pack, target.get('mona_accounts'), [...target.keys()])
    for (const [key, value] of entries) target.set(key, value)
    assert.deepEqual(target.get('mona_accounts').allAccounts.map(a => a.id), [1, 9, 10])
    assert.equal(target.get('mona_accounts').currentAccountId, 1)
    assert.deepEqual(target.get('mona_account_artifacts_1'), before.get('mona_account_artifacts_1'))
    assert.deepEqual(target.get('mona_account_calculation_history_8_70'), { old: true })
    const restored = (await capture(target)).accounts[2]
    assert.deepEqual(restored.data, pack.accounts[1].data)
    assert.deepEqual(restored.history.records[0].detail, pack.accounts[1].history.records[0].detail)
    assert.equal(restored.history.records[0].row.accountId, 10)
    assert.throws(() => appendBackup(pack, target.get('mona_accounts'), [...target.keys()]), /已导入/)
})

test('missing details, unsupported versions, duplicate IDs and credential fields stop before restore', async () => {
    const saved = source(), pack = await capture(saved)
    saved.delete('mona_account_calculation_history_2_7')
    await assert.rejects(capture(saved), /7 缺少详情/)
    assert.throws(() => validateBackup({ ...pack, version: 2 }), /版本/)
    assert.throws(() => validateBackup({ ...pack, accounts: [pack.accounts[0], pack.accounts[0]] }), /标识/)
    pack.accounts[0].data.miyoushe = { sessionToken: 'synthetic-private' }
    assert.throws(() => validateBackup(pack), /凭据/)
})

test('complete backups restore independent DSL libraries to the new account IDs', async () => {
    const original = source()
    const generated = {id: 'generated', name: '合成生成手法', character: 'Amber', weapon: null,
        source: 'state opening = { buffs: [] }\nresult = 0',
        generator: {character: 'Amber', entries: [], states: [{name: 'opening', buffs: []}]}}
    const handwritten = {id: 'manual', name: '合成手写手法', character: 'Amber', source: 'result = 7',
        generator: null, weapon: null}
    original.set('mona_account_dsl_library_1', [handwritten])
    original.set('mona_account_dsl_library_2', JSON.stringify([generated, handwritten]))

    const pack = validateBackup(JSON.parse(JSON.stringify(await capture(original))))
    assert.deepEqual(pack.accounts[0].data.dslLibrary, [handwritten])
    assert.deepEqual(pack.accounts[1].data.dslLibrary, [generated, handwritten])

    const registry = {currentAccountId: 1, allAccounts: [{id: 1, name: '本地'}]}
    const local = new Map([['mona_accounts', registry], ['mona_account_dsl_library_1', [generated]]])
    for (const [key, value] of appendBackup(pack, registry, [...local.keys()])) local.set(key, value)
    assert.deepEqual(local.get('mona_account_dsl_library_1'), [generated])
    assert.deepEqual(local.get('mona_account_dsl_library_2'), [handwritten])
    assert.deepEqual(local.get('mona_account_dsl_library_3'), [generated, handwritten])
    assert.equal(local.get('mona_accounts').currentAccountId, 1)
})

test('version 1 backups without the DSL field still restore', async () => {
    const pack = await capture(source())
    for (const account of pack.accounts) delete account.data.dslLibrary
    const registry = {currentAccountId: 1, allAccounts: [{id: 1, name: '本地'}]}
    const writes = new Map(appendBackup(validateBackup(pack), registry, []))
    assert.deepEqual(writes.get('mona_accounts').allAccounts.map(account => account.id), [1, 2, 3])
    assert.ok(![...writes.keys()].some(key => key.startsWith('mona_account_dsl_library_')))
    pack.accounts[0].data.dslLibrary = {}
    assert.throws(() => validateBackup(pack), /dslLibrary/)
})

test('backup import continues past retired IDs and history keys use their owning account ID', async () => {
    const pack = await capture(source())
    const registry = { currentAccountId: 1, allAccounts: [{ id: 1, name: '本地' }], lastAccountId: 12 }
    const writes = new Map(appendBackup(pack, registry, ['mona_account_calculation_history_2_1000']))
    assert.deepEqual(writes.get('mona_accounts').allAccounts.map(account => account.id), [1, 13, 14])
    assert.equal(writes.get('mona_accounts').lastAccountId, 14)
    assert.equal(accountOwnerId('mona_account_calculation_history_2_1000'), 2)
    assert.equal(accountOwnerId('mona_cloud_profiles_v1'), undefined)
})

test('导入旧备份只修复同 UID 内唯一完全匹配的失效装备编号', async () => {
    const saved = source()
    const uid = '100000001', other = '100000002'
    const flower = {position:'flower', setName:'GladiatorsFinale', star:5, level:20,
        mainTag:{name:'lifeStatic',value:4780}, normalTags:[{name:'critical',value:.0311}]}
    const feather = {...flower,position:'feather'}
    const sand = {...flower,position:'sand'}
    const cup = {...flower,position:'cup'}
    saved.set('mona_account_artifacts_2',{
        flower:[{...flower,id:101},{...flower,id:106,normalTags:[{name:'critical',value:.03110001}]}],
        feather:[{...feather,id:102},{...feather,id:103}],sand:[{...sand,id:104}],cup:[{...cup,id:105}]
    })
    const key = uid + ':10000021:Pyro'
    const gearIds = [1,2,3,105,-1]
    saved.set('mona_account_miyoushe_2',{
        uidArtifactIds:{[uid]:[101,102,103,105,106],[other]:[104]},
        rosterLoadouts:{
            [key]:{active:'搭配',original:gearIds,draft:[1,1,3,105,-1],configs:[{name:'搭配',ids:[1,2,3,-1,-1]}]},
            [other]:{original:gearIds,configs:[]}
        },
        entries:[{uid,key,presetName:'游戏内',artifactIds:gearIds,equippedArtifacts:[flower,feather,sand,cup]}]
    })
    saved.set('mona_account_presets_2',{
        游戏内:{item:{miyousheKey:key,artifactIds:[1,2,-1,105,-1]}},
        自定义:{item:{artifactIds:gearIds}}
    })
    const pack = await capture(saved)
    const original = structuredClone(pack)
    const restored = new Map(appendBackup(pack,{allAccounts:[],currentAccountId:undefined},[]))
    assert.deepEqual(restored.get('mona_account_miyoushe_2').entries[0].artifactIds,[101,2,3,105,-1])
    assert.deepEqual(restored.get('mona_account_presets_2').游戏内.item.artifactIds,[101,2,-1,105,-1])
    assert.deepEqual(restored.get('mona_account_presets_2').自定义.item.artifactIds,gearIds)
    const loadouts = restored.get('mona_account_miyoushe_2').rosterLoadouts
    assert.deepEqual(loadouts[key].original,[101,2,3,105,-1])
    assert.deepEqual(loadouts[key].draft,[101,1,3,105,-1])
    assert.deepEqual(loadouts[key].configs[0].ids,[101,2,3,-1,-1])
    assert.deepEqual(loadouts[other].original,gearIds)
    assert.deepEqual(pack,original)

    const conflicted = structuredClone(pack)
    const roster = conflicted.accounts[1].data.miyoushe
    roster.entries.push({uid,key:uid+':10000022:Pyro',artifactIds:[9],equippedArtifacts:[flower]})
    const rerun = new Map(appendBackup(conflicted,{allAccounts:[],currentAccountId:undefined},[]))
    assert.deepEqual(rerun.get('mona_account_miyoushe_2').entries.map(row => row.artifactIds[0]),[1,9])
})
