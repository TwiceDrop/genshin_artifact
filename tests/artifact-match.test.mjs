import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import characters from '../src/assets/_gen_character.js'
import sets from '../src/assets/_gen_artifact.js'
import { characterRoster, buildProfiles, coverage } from '../src/algorithms/artifact-match-profiles.mjs'

const locale = JSON.parse(readFileSync(new URL('../src/i18n/generated/zh-cn.json', import.meta.url)))
const roster = characterRoster(characters, locale)
const profiles = buildProfiles(roster)
const find = (name, style) => profiles.find(p => p.name === name && (!style || p.style === style))

test('角色表覆盖所有元素和双主角，缺项具名，套装名称对应现有五星效果', () => {
    assert.equal(roster.length, Object.keys(characters).length - 7)
    assert.equal(roster.filter(r => r.name === '旅行者（冰）').length, 1)
    const missing = coverage(roster, profiles)
    assert.deepEqual(missing.map(r => r.name).sort(), ['瓦列里', '安娜丝塔夏', '达妮卡'].sort())
    const setNames = new Set(Object.values(sets).filter(s => s.maxStar === 5).map(s => locale[s.nameLocale]))
    for (const p of profiles) {
        for (const set of [...p.best, ...p.alternatives, ...p.pairs]) assert.ok(setNames.has(set), p.name + ' ' + set)
    }
    assert.ok(find('雷电将军').best.includes('绝缘之旗印'))
    assert.deepEqual(find('雷电将军', '超绽放').mains.sand.first, ['elementalMastery'])
    assert.equal(find('钟离', '纯盾辅助').weights.cpct, 0)
    assert.ok(find('钟离', '大招输出').weights.cpct)
    assert.equal(find('枫原万叶', '西风剑辅助').weights.cpct, 100)
})

import { matchArtifact, matchesFilter } from '../src/algorithms/artifact-match.mjs'
import { analyzePotential } from '../src/algorithms/artifact-potential.mjs'

const stat = (name, value) => ({ name, value })
const item = { position: 'feather', star: 5, level: 16, setName: 'emblemOfSeveredFate',
    mainTag: stat('attackStatic', 258), normalTags: [stat('critical', .039), stat('criticalDamage', .078),
        stat('attackPercentage', .058), stat('lifeStatic', 1494)] }
const near = (a,b) => assert.ok(Math.abs(a - b) < 1e-9, a + ' != ' + b)
const custom = (name, key, id) => ({ ...find(name), id, fixed: true, weights: { [key]: 100 }, target: 15 })

test('最后一次强化命中暴击或暴伤的并集是 1/2，重复预设和重复角色不叠加', () => {
    const a = custom('雷电将军','cpct','a'), b = custom('夜兰','cdmg','b')
    const result = matchArtifact(item, '绝缘之旗印', [a, b, { ...a, id: 'c' }])
    near(result.probability, .5)
    assert.equal(result.potential, 2)
    assert.equal(result.current, 0)
    assert.equal(result.setCount, 2)
    for (const row of result.rows) {
        near(row.chance, .25)
        near(row.effectiveChance, .25)
        assert.equal(row.effective, 1)
        assert.equal(row.upgrades, 0)
        assert.equal(row.set, '推荐四件套')
    }
    near(matchArtifact(item, '绝缘之旗印', [a, { ...a, id: 'c' }]).probability, .25)
})

test('三词条新补精通才可能使超绽放达标，散件与喵喵分布各自保持一致', () => {
    const piece = { ...item, level: 0, mainTag: stat('attackStatic', 47), normalTags: item.normalTags.slice(0, 3) }
    const base = find('雷电将军'), em = find('雷电将军', '超绽放')
    const result = matchArtifact(piece, '海染砗磲', [base, em])
    const [one, two] = result.rows
    assert.equal(one.set, '散件')
    assert.equal(two.effective, 0)
    near(two.effectiveChance, 1/7)
    assert.ok(two.chance > 0 && two.chance < 1/7)
    const single = analyzePotential(piece, { character: '雷电将军' })
    for (const key of ['current','expected','min','max']) near(one[key], single[key])
    assert.equal(one.distribution.length, single.distribution.length)
    for (const [i, r] of one.distribution.entries()) {
        assert.equal(r.score, single.distribution[i].score)
        near(r.probability, single.distribution[i].probability)
    }
    assert.ok(matchesFilter(result, { name: base.name, style: em.id, set: 'off' }))
    assert.ok(!matchesFilter(result, { name: base.name, style: em.id, effective: 1 }))
    assert.ok(!matchesFilter(result, { set: 'set' }))
})

test('治疗、生命、防御、精通与元素杯遵守主属性限制，满级不再预测命中', () => {
    for (const [name, slot, key, value] of [['班尼特','head','cureEffect',.359],['钟离','sand','lifePercentage',.466],
        ['荒泷一斗','sand','defendPercentage',.583],['枫原万叶','cup','elementalMastery',187],['夜兰','cup','waterBonus',.466]]) {
        const piece = { ...item, level: 20, position: slot, mainTag: stat(key,value),
            normalTags: [...item.normalTags.slice(0,3), stat('lifeStatic',1793)] }
        const { rows: [row, wrong] } = matchArtifact(piece, '绝缘之旗印', [find(name),find('雷电将军')])
        assert.equal(row.main, '首选')
        assert.equal(row.effectiveChance, 0)
        assert.equal(row.current, row.expected)
        if (name === '夜兰') assert.equal(wrong.eligible, false)
    }
})

test('预设命座和武器独立生效，同角色不会重复统计', () => {
    const builds = buildProfiles(roster, [
        { name: '夜兰', preset: '甲', options: { weaponName: '若水', cons: 1 } },
        { name: '夜兰', preset: '乙', options: { cons: 0 } },
    ]).filter(p => p.preset)
    assert.equal(builds[0].weights.hp, 100)
    assert.equal(builds[0].weights.recharge, 55)
    assert.equal(builds[1].weights.recharge, 100)
    const result = matchArtifact(item, '千岩牢固', builds.map(p => ({ ...p, target: 1 })))
    assert.equal(result.count, 1)
    assert.equal(result.rows[0].set, '2+2')
})

test('批量筛选复用结果，修改角色目标或单件时重新判断，失败项不算无适配', async () => {
    const { createInventoryMatcher } = await import('../src/algorithms/artifact-match.mjs')
    const batch = createInventoryMatcher()
    const items = [{ ...item, id: 1 }, { ...item, id: 2, normalTags: [] }]
    const roles = [custom('雷电将军','cpct','a')]
    const request = { items, profiles: roles, sets: { [item.setName]: '绝缘之旗印' }, filter: { chance: 25, count: 1 } }
    assert.deepEqual(batch(request).ids, [1])
    assert.equal(batch(request).reused, 1)
    request.filter = { none: true }
    assert.deepEqual(batch(request).ids, [])
    roles[0].target = 60
    assert.deepEqual(batch(request).ids, [1])
    assert.equal(batch(request).invalid, 1)
    items[0].normalTags = []
    assert.deepEqual(batch(request).ids, [])
})

test('待完善角色仅按用户流派参与，账号范围和重点范围均不混入未选角色', async () => {
    const { selectProfiles } = await import('../src/algorithms/artifact-match.mjs')
    const customRole = { ...custom('雷电将军', 'atk', 'manual'), custom:true, name:'安娜丝塔夏', elem:'cryo', style:'用户流派' }
    assert.equal(find('安娜丝塔夏'), undefined)
    const updated = buildProfiles(roster, [], { manual: customRole })
    const chosen = selectProfiles(updated, 'manual', ['安娜丝塔夏'])
    assert.deepEqual(chosen, [customRole])
    assert.ok(coverage(roster,updated).find(p => p.name === '安娜丝塔夏').missing.includes('喵喵权重'))
    assert.equal(selectProfiles(updated, 'owned', []).length, 0)
    assert.ok(selectProfiles(updated, 'focus', ['夜兰']).every(p => p.name === '夜兰'))
    const flower = { ...item, position:'flower', mainTag:stat('lifeStatic',3967),
        normalTags:[...item.normalTags.slice(0,3), stat('attackStatic',97)] }
    const row = matchArtifact(flower, '肇史之遗', chosen).rows[0]
    // 等级 90 的角色基础攻击 356.38，喵喵固定武器基数 520。
    near(row.tags[3].score, Math.round(97 * 100 / (356.38+520) / (3.885 * 1.5 * 6 + 3.885 * 5 * 100 / (356.38+520)) * 66 * 10) / 10)
})
