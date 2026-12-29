import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import buffs from '../src/assets/_gen_buff.js'
import { BUFF_RULE_SCHEMA } from '../beta-data/buff-rule-schema.mjs'
import weapons from '../src/assets/_gen_weapon.js'
import characters from '../src/assets/_gen_character.js'
import { groupCharacterBuffs, characterBuffProfile, buffAvailability, bindBuffConfig, availableCharacterBuffs, groupSelectedBuffs } from '../src/algorithms/buff-groups/index.mjs'
const rules = JSON.parse(fs.readFileSync(new URL('../src/algorithms/buff-groups/ownership.json',import.meta.url)))

test('单人自定义 BUFF 各有一个数值输入，目录与原生参数一致', () => {
    const locale = lang => JSON.parse(fs.readFileSync(new URL('../src/i18n/generated/' + lang + '.json', import.meta.url)))
    const zh = locale('zh-cn'), en = locale('en')
    const effects = JSON.parse(fs.readFileSync(new URL('../kuutar_core/src/effects.json', import.meta.url)))
    for (const [name, label, initial, flat] of [
        ['DefPenetration', '无视防御力', 0],
        ['EnhanceOrdinaryReaction', '普通元素反应伤害加成', 0],
        ['ExtraDmgMoonReaction', '月曜反应基础伤害定额增加', 0, true],
        ['ExtraDmgStellarReaction', '星烁反应基础伤害定额增加', 0, true],
        ['StellarConductDamageMultiplier', '直接星超导-造成原本伤害%', 100],
        ['FinalDamageMultiplier', '最终伤害倍率', 100],
        ['ShieldStrength', '护盾强效', 0],
        ['IncomingHealingBonus', '受治疗加成', 0],
    ]) {
        const item = buffs[name]
        assert.equal(item?.genre, 'Common', name)
        assert.notEqual(item.selectable, false)
        assert.equal(zh[item.nameLocale], label)
        assert.ok(en[item.nameLocale])
        const fields = [{name:flat ? 'value' : 'p', type:flat ? 'floatInput' : 'floatPercentageInput', default:initial}]
        assert.deepEqual(item.config.map(({title, ...field}) => field), fields)
        assert.deepEqual(BUFF_RULE_SCHEMA[name], {label, fields})
        assert.deepEqual(effects[name].fields, fields)
    }
})

test('角色设置和队友 BUFF 分别填写冰与非冰来源的荣勋', () => {
    const zh = JSON.parse(fs.readFileSync(new URL('../src/i18n/generated/zh-cn.json', import.meta.url)))
    const effects = JSON.parse(fs.readFileSync(new URL('../kuutar_core/src/effects.json', import.meta.url)))
    const buff = buffs.AnastasyaHonors
    for (const config of [characters.Anastasya.config, buff.config]) {
        const fields = config.filter(field => field.name.endsWith('honors'))
        assert.deepEqual(fields.map(field => [field.name, zh[field.title]]), [
            ['cryo_honors', '冰元素角色的荣勋'], ['non_cryo_honors', '非冰元素角色的荣勋'],
        ])
    }
    assert.deepEqual(buff.config.map(({title, ...field}) => field), effects.AnastasyaHonors.fields)
    assert.deepEqual(BUFF_RULE_SCHEMA.AnastasyaHonors.fields, effects.AnastasyaHonors.fields)
    const manual = {AnastasyaHonors:{cryo_honors:0.5, non_cryo_honors:1.5}}
    assert.deepEqual(bindBuffConfig(buff, {constellation:1}, manual).AnastasyaHonors,
        {...manual.AnastasyaHonors, c1:true, c4:false})
})

test('春潮可从武器 BUFF 选择，默认精一初段，沿用武器描述和强化开关', () => {
    const zh = JSON.parse(fs.readFileSync(new URL('../src/i18n/generated/zh-cn.json', import.meta.url)))
    const item = Object.values(buffs).find(b => b.genre === 'Weapon' && b.selectable !== false && zh[b.nameLocale] === '春潮·侍者的律准')
    assert.ok(item)
    assert.equal(item.description, weapons.TorrentsOfSpring.effect)
    assert.equal(item.badge, weapons.TorrentsOfSpring.url)
    assert.deepEqual(item.config.map(c => [zh[c.title], c.name, c.type, c.default]), [
        ['精炼等级', 'refine', 'intInput', 1],
        ['触发星超导或星超导直伤命中', 'stellar_hit', 'bool', false],
    ])
    assert.deepEqual([item.config[0].min, item.config[0].max], [1, 5])
})

test('菲林斯二命与伊涅芙一命按来源命座解锁，保留满辉和攻击力设置', () => {
    const groups = groupCharacterBuffs(Object.values(buffs), rules)
    const zh = JSON.parse(fs.readFileSync(new URL('../src/i18n/generated/zh-cn.json', import.meta.url)))
    const effects = JSON.parse(fs.readFileSync(new URL('../kuutar_core/src/effects.json', import.meta.url)))
    for (const [owner, name, constellation, manual, description] of [
        ['Flins', 'FlinsC2', 2, {full_moon:false}, /满辉.*25% 雷元素抗性.*7 秒/],
        ['Ineffa', 'IneffaC1', 1, {atk:1250}, /100 点伊涅芙攻击力.*2.5% 月感电.*50%.*20 秒/],
    ]) {
        const item = buffs[name]
        assert.equal(zh[item.nameLocale], BUFF_RULE_SCHEMA[name].label)
        assert.match(zh[item.description], description)
        assert.deepEqual(item.config.map(({title, ...field}) => field), effects[name].fields)
        assert.deepEqual(BUFF_RULE_SCHEMA[name].fields, effects[name].fields)
        const group = groups.find(g => g.character === owner).buffs
        const available = level => availableCharacterBuffs(group, rules, {constellation:level}).some(b => b.name === name)
        assert.equal(available(constellation - 1), false)
        assert.equal(available(constellation), true)
        assert.deepEqual(bindBuffConfig(buffs[name], {constellation}, {[name]:manual}), {[name]:manual})
    }
})

test('bulk addition excludes locked constellations and existing buffs, including repeat clicks', () => {
    const odette = groupCharacterBuffs(Object.values(buffs),rules).find(g => g.character === 'Odette').buffs
    const existing = ['OdetteTalent1']
    const available = availableCharacterBuffs(odette,rules,{constellation:3},existing)
    assert.deepEqual(available.map(b => b.name), ['OdetteMarvelousSplendor','OdetteC2MarvelousSplendor','OdetteC2SoloDance'])
    const after = existing.concat(available.map(b => b.name))
    assert.deepEqual(availableCharacterBuffs(odette,rules,{constellation:3},after),[])
    assert.deepEqual(availableCharacterBuffs(odette,rules,{constellation:6},after).map(b => b.name), ['OdetteC4SnowSwanDream','OdetteC6MarvelousSplendor'])
    assert.equal(availableCharacterBuffs(odette,rules,{constellation:0}).length,2)
})

test('selected character grouping preserves editable entries, IDs and disabled states', () => {
    const entries = [
        {id:1,name:'OdetteTalent1',config:{OdetteTalent1:{atk:1234}},lock:false},
        {id:2,name:'BennettQ',config:{BennettQ:{base_atk:700,skill3:6,c1:false}},lock:true},
        {id:3,name:'OdetteMarvelousSplendor',config:{OdetteMarvelousSplendor:{stacks:3}},lock:false},
        {id:4,name:'ResonancePolestarField',config:{},lock:false},
    ]
    const grouped = groupSelectedBuffs(entries,buffs,rules)
    assert.deepEqual(grouped.characters.map(g => g.character), ['Odette','Bennett'])
    assert.strictEqual(grouped.characters[0].buffs[0],entries[0])
    assert.strictEqual(grouped.characters[0].buffs[1],entries[2])
    assert.strictEqual(grouped.characters[1].buffs[0],entries[1])
    assert.equal(grouped.characters[1].buffs[0].lock,true)
    assert.strictEqual(grouped.other[0],entries[3])
    assert.equal(groupSelectedBuffs(entries.filter(e => e.id !== 2),buffs,rules).characters.length,1)
})
test('every character buff has a reviewed owner and each selectable buff appears exactly once', () => {
    const expected = Object.values(buffs).filter(b => b.genre === 'Character')
    assert.deepEqual(Object.keys(rules).sort(), expected.map(b=>b.name).sort())
    for (const rule of Object.values(rules)) assert.ok(characters[rule.character] || rule.character === 'Traveler')
    const groups = groupCharacterBuffs(Object.values(buffs), rules)
    // Old presets can contain the combined Mitya buff. The picker offers its individual effects.
    assert.equal(buffs.MityaSupport.selectable, false)
    const selectable = expected.filter(b => b.selectable !== false).map(b => b.name)
    assert.deepEqual(groups.flatMap(g => g.buffs.map(b => b.name)).sort(), selectable.sort())
    assert.equal(groups.find(g=>g.character==='Anastasya').buffs.length,6)
    assert.equal(groups.find(g=>g.character==='Danica').buffs.length,5)
    assert.equal(groups.find(g=>g.character==='Odette').buffs.length,6)
    assert.ok(groups.every(g=>g.character !== 'Unmapped'))
})
test('profile selection is isolated by UID and converts zero-based talents only once', () => {
    const presets = { a:{item:{character:{name:'Odette',constellation:3,skill1:0,skill2:12,skill3:5}}}, b:{item:{character:{name:'Odette',constellation:0,skill1:0,skill2:0,skill3:0}}} }
    const entries = [{uid:'111111111',key:'a',presetName:'a'},{uid:'222222222',key:'b',presetName:'b'}]
    const a = characterBuffProfile('Odette','111111111',entries,presets)
    assert.deepEqual([a.constellation,a.skill1,a.skill2,a.skill3],[3,1,13,6])
    assert.equal(characterBuffProfile('Odette','222222222',entries,presets).constellation,0)
    assert.equal(characterBuffProfile('Odette','333333333',entries,presets).imported,false)
    assert.equal(buffAvailability(rules.OdetteC2SoloDance,a).allowed,true)
    assert.equal(buffAvailability(rules.OdetteC4SnowSwanDream,a).allowed,false)
})
test('bound talent and constellation parameters preserve manual combat assumptions', () => {
    const profile = {constellation:0,skill1:1,skill2:13,skill3:6}
    const bennett = bindBuffConfig(buffs.BennettQ,profile).BennettQ
    assert.equal(bennett.skill3,6); assert.equal(bennett.c1,false); assert.equal(bennett.base_atk,800)
    const alyosha = bindBuffConfig(buffs.AlyoshaHunterPrecision,profile).AlyoshaHunterPrecision
    assert.equal(alyosha.skill_level,13); assert.equal(alyosha.stacks,1); assert.equal(alyosha.c6,false)
    const c6 = bindBuffConfig(buffs.AlyoshaHunterPrecision,{...profile,constellation:6}).AlyoshaHunterPrecision
    assert.equal(c6.stacks,2); assert.equal(c6.c6,true)
    assert.equal(bindBuffConfig(buffs.OdetteC4SnowSwanDream,profile).OdetteC4SnowSwanDream.burst_level,6)
    assert.equal(bindBuffConfig(buffs.MonaQ,{...profile,constellation:6}).MonaQ.c4,true)
    assert.equal(bindBuffConfig(buffs.MonaQ,{...profile,constellation:6}).MonaQ.c4_magus,buffs.MonaQ.config.find(c=>c.name==='c4_magus').default)
    assert.equal(bindBuffConfig(buffs.SandroneC1,profile),'NoConfig')
    const manual = bindBuffConfig(buffs.AlyoshaHunterPrecision,profile,{AlyoshaHunterPrecision:{c6:true,stacks:2,skill_level:1,stellar_conduct:false}}).AlyoshaHunterPrecision
    assert.equal(manual.c6,false); assert.equal(manual.stacks,1); assert.equal(manual.skill_level,13); assert.equal(manual.stellar_conduct,false)
})
