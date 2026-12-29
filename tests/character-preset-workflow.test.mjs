import test from 'node:test'
import assert from 'node:assert/strict'
import { presetSource, presetDisplayName, filterPresets, createCustomPreset, refreshGamePreset, readPresetConfiguration,
    snapshotPreset, applyPresetArtifacts, usesPresetGear, gamePresetGear, savedPresetIds,
    editedPresetSnapshot } from '../src/utils/preset-workflow.mjs'

test('旧荣勋按原受益者读取，编辑后的两项独立保存', () => {
    const defaults = {enemy:{}, infusion:'None', skill:{}, singleConfig:{}}
    const queen = {character:{name:'Anastasya',params:{Anastasya:{honors:3.5}}}}
    assert.deepEqual(readPresetConfiguration(queen, defaults).character.params.Anastasya,
        {cryo_honors:3.5, non_cryo_honors:0})
    const old = {character:{name:'Danica'}, buffs:[{name:'AnastasyaHonors',config:{AnastasyaHonors:{honors:2,c1:true}}}]}
    const edited = readPresetConfiguration(old, {...defaults, element:'Electro'})
    const shares = edited.buffs[0].config.AnastasyaHonors
    assert.deepEqual(shares, {cryo_honors:0, non_cryo_honors:2, c1:true})
    Object.assign(shares, {cryo_honors:1, non_cryo_honors:1})
    assert.deepEqual(readPresetConfiguration(edited, {...defaults, element:'Cryo'}).buffs, edited.buffs)
    assert.equal(old.buffs[0].config.AnastasyaHonors.honors, 2)
    assert.equal(queen.character.params.Anastasya.honors, 3.5)
})

test('游戏内预设只从角色卡补齐缺件，换一件不清掉其余快照', () => {
    const positions = ['flower', 'feather', 'sand', 'cup', 'head']
    const row = {equippedArtifacts: positions.map((position, i) => ({position, id: i + 1, level: 16})).reverse()}
    const item = {artifactIds: [1, -1, 3, 4, -1]}
    const inventory = new Map([[1, {id: 1, position: 'flower', level: 20}],
        [7, {id: 7, position: 'cup', level: 20}], [Number.MAX_SAFE_INTEGER, {position: 'head'}]])
    const original = structuredClone({item, row, inventory})
    const {ids, snapshot} = gamePresetGear(item, row, inventory)
    assert.deepEqual(ids.map(id => snapshot[id].position), positions)
    assert.deepEqual(ids.map(id => snapshot[id].level), [20, 16, 16, 16, 16])
    assert.equal(new Set(ids).size, 5)
    assert.ok(ids.slice(1).every(id => !inventory.has(id)))
    assert.deepEqual(savedPresetIds(ids, snapshot), item.artifactIds)
    ids[3] = 7
    ids[1] = -1
    const edited = editedPresetSnapshot(ids, snapshot, inventory)
    assert.equal(edited[7], inventory.get(7))
    assert.equal(edited[ids[2]].position, 'sand')
    assert.deepEqual(savedPresetIds(ids, edited), [1, -1, 3, 7, -1])
    assert.equal(editedPresetSnapshot([1, -1, -1, 7, -1], edited, inventory), null)
    assert.deepEqual({item, row, inventory}, original)
})

test('整套来自角色卡时不依赖旧编号，确实为空的部位保持为空', () => {
    const row = {equippedArtifacts: ['flower','feather','sand','cup','head'].map(position => ({position}))}
    const {ids, snapshot} = gamePresetGear({artifactIds: [-1,-1,-1,-1,-1]}, row, new Map())
    assert.equal(new Set(ids).size, 5)
    assert.ok(ids.every(id => id >= 0 && snapshot[id].id === id))
    const inventory = new Map([[2, {id:2, position:'feather'}]])
    assert.deepEqual(gamePresetGear({artifactIds:[-1,2,-1,-1,-1]}, {}, inventory),
        {ids:[-1,2,-1,-1,-1], snapshot:null})
})

test('读取旧角色配置时只补编辑副本，独立设置的星超导层数优先', () => {
    const defaults = {enemy: {}, infusion: 'None', skill: {config: {Venti: {wind_active: false}}}, singleConfig: {}}
    const saved = {character: {name: 'Cyno', params: {Cyno: {c2_stack: 2}}}}
    assert.equal(readPresetConfiguration(saved, defaults).character.params.Cyno.c2_stellar_stack, 2)
    assert.deepEqual(saved.character.params.Cyno, {c2_stack: 2})
    saved.character.params.Cyno.c2_stellar_stack = 0
    assert.equal(readPresetConfiguration(saved, defaults).character.params.Cyno.c2_stellar_stack, 0)
    const venti = {character: {name: 'Venti'}, skill: {index: 15, config: 'NoConfig'}}
    assert.deepEqual(readPresetConfiguration(venti, defaults).skill, {index: 15, config: defaults.skill.config})
    assert.equal(venti.skill.config, 'NoConfig')
})

test('旧银昼预设读取时将开关移入武器，并保留原存档', () => {
    const defaults = {enemy: {}, infusion: 'None', skill: {}, singleConfig: {}}
    for (const enabled of [true, false]) {
        const saved = {character: {name: 'Anastasya', params: {Anastasya: {protection: 2, silverdawn: enabled}}},
            weapon: {name: 'Silverdawn', params: {Silverdawn: {silverdawn: !enabled}}}}
        const restored = readPresetConfiguration(saved, defaults)
        assert.deepEqual(restored.character.params.Anastasya, {protection: 2})
        assert.equal(restored.weapon.params.Silverdawn.silverdawn, enabled)
        assert.equal(saved.character.params.Anastasya.silverdawn, enabled)
        assert.equal(saved.weapon.params.Silverdawn.silverdawn, !enabled)
    }
})

test('游戏内预设按 UID 显示和搜索，自定义和套装名称按原名显示', () => {
    const name = '米游社 111111111 · 安柏'
    const item = { miyousheKey: '111111111:10000021:Pyro', character: { name: 'Amber' } }
    const game = { name, item }
    const custom = { name, item: { character: item.character } }
    const loadout = { name: '另一套', item, loadout: {} }
    assert.equal(presetDisplayName(name, game.item), '游戏内-111111111')
    assert.equal(presetDisplayName(name, custom.item), name)
    const search = (source, search) => filterPresets([game, custom, loadout],
        { source, uid: '111111111', search }, () => '安柏')
    assert.deepEqual(search('game', '游戏内-111111111'), [game])
    assert.deepEqual(search('custom', '另一套'), [loadout])
    assert.deepEqual(search('custom', '游戏内-'), [])
})

test('分类不改旧配置；游戏刷新保留手动条件，另存自定义不再随来源同步', () => {
    const old = {
        name: '测试游戏角色', miyousheKey: '111111111:10000021:Pyro', artifactIds: [1, 2, 3, 4, 5],
        character: {name: 'Amber', level: 80, params: {Amber: {aimed: true}}},
        weapon: {name: 'PolarStar', level: 80, params: {PolarStar: {stack: 3}}},
        buffs: [{name: 'fixture', lock: false, config: {value: 12}}],
        enemy: {level: 100}, infusion: 'Pyro', skill: {index: 2, config: 'NoConfig'},
        singleConfig: {test: {active: true}}, constraint: {minRecharge: 1.8},
    }
    const before = structuredClone(old)
    assert.equal(presetSource(old), 'game')
    const custom = createCustomPreset({}, '测试自定义', old)
    assert.equal(presetSource(custom), 'custom')
    const incoming = {name: '导入名称', character: {name: 'Amber', level: 90, params: 'NoConfig'},
        weapon: {name: 'PolarStar', level: 90, params: {PolarStar: {stack: 0}}}}
    const updated = refreshGamePreset(old, incoming, [6, 7, 8, 9, 10], old.miyousheKey, old.name)
    assert.equal(updated.character.level, 90)
    assert.equal(updated.weapon.params.PolarStar.stack, 3)
    assert.deepEqual(updated.artifactIds, [6, 7, 8, 9, 10])
    assert.deepEqual(updated.buffs, before.buffs)
    assert.deepEqual(updated.enemy, {level: 100})
    assert.deepEqual(updated.constraint, {minRecharge: 1.8})
    assert.deepEqual(custom.artifactIds, [1, 2, 3, 4, 5])
    assert.deepEqual(old, before)
    updated.buffs[0].config.value = 99
    assert.equal(old.buffs[0].config.value, 12)
    assert.throws(() => createCustomPreset({'测试自定义': {item: custom}}, '测试自定义', old), /已有同名预设/)
})

test('旧预设按原使用模式合并套装条件，保留零覆盖率和其余字段', () => {
    const defaults = {enemy: {}, infusion: 'None', skill: {}, singleConfig: {set: {rate: 1, stacks: 2}}}
    const preset = {singleConfig: {set: {rate: 0}}, artifactConfig: {set: {rate: 0.6}, other: {active: true}}}
    for (const [mode, expected] of [['auto', 0], ['custom', 0.6]]) {
        const saved = {...preset, artifactEffectMode: mode}
        assert.deepEqual(readPresetConfiguration(saved, defaults).singleConfig,
            {set: {rate: expected, stacks: 2}, other: {active: true}})
    }
    assert.equal(readPresetConfiguration({...preset, optimizationMode: 'panel'}, defaults).singleConfig.set.rate, 0.6)
    assert.equal(preset.singleConfig.set.rate, 0)
})

test('当前面板完整保存并恢复；旧字段使用约定初始值；应用结果只换装备且拒绝缺失/变更的历史装备', () => {
    const defaults = {enemy: {level: 90, pyro_res: 0.1}, infusion: 'None',
        skill: {index: 0, config: 'NoConfig'}, singleConfig: {fixture: {stack: 1}}}
    const state = {name: '测试', character: {name: 'Amber'}, weapon: {name: 'PolarStar'},
        buffs: [{id: 12, name: 'test', lock: true, config: 'NoConfig'}],
        enemy: {level: 110, pyro_res: -0.2}, infusion: 'Pyro',
        skill: {index: 3, config: {Amber: {aimed: true}}}, singleConfig: {fixture: {stack: 4}}}
    const saved = snapshotPreset(state)
    assert.equal('id' in saved.buffs[0], false)
    assert.deepEqual(readPresetConfiguration(saved, defaults), saved)
    assert.deepEqual(readPresetConfiguration({name: '旧预设'}, defaults), {name: '旧预设', ...defaults})
    const positions = ['flower', 'feather', 'sand', 'cup', 'head']
    const items = positions.map((position, id) => ({id, position, setName: 'GladiatorFinale', level: 20, star: 5,
        mainTag: {name: 'attackStatic', value: 311}, normalTags: [{name: 'critical', value: 0.031}]}))
    const inventory = new Map(items.map(item => [item.id, structuredClone(item)]))
    const target = {...state, miyousheKey: '111111111:10000021:Pyro', artifactIds: [10, 11, 12, 13, 14]}
    const result = applyPresetArtifacts(target, [0, 1, 2, 3, 4], items, inventory)
    assert.deepEqual(result, {...target, artifactIds: [0, 1, 2, 3, 4]})
    assert.deepEqual(target.artifactIds, [10, 11, 12, 13, 14])
    assert.throws(() => applyPresetArtifacts(target, [0, 1, -1, 3, 4], items, inventory), /不足五件/)
    inventory.get(1).level = 0
    assert.throws(() => applyPresetArtifacts(target, [0, 1, 2, 3, 4], items, inventory), /发生变化/)
    inventory.delete(1)
    assert.throws(() => applyPresetArtifacts(target, [0, 1, 2, 3, 4], items, inventory), /仓库移除/)
})

test('切换到游戏内预设并保留 BUFF 时使用目标装备', () => {
    const game = {miyousheKey: '100000001:10000021:Pyro', artifactIds: [6, 7, 8, 9, 10]}
    assert.equal(usesPresetGear(game, true), true)
    assert.equal(usesPresetGear(game, false), true)
    assert.equal(usesPresetGear({}, true), false)
    assert.equal(usesPresetGear(game, true, {ids: [11, 12, 13, 14, 15]}), false)
})
