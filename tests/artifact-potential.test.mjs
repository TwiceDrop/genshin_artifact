import test from 'node:test'
import { readFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { enhancementOutcomes } from '../src/algorithms/artifact-enhancement.mjs'

import { analyzePotential, analyzePotentialBatch, probabilityAtLeast } from '../src/algorithms/artifact-potential.mjs'
import { rankingContext, scoreBuild } from '../src/algorithms/artifact-score/score.mjs'

const main = JSON.parse(readFileSync(new URL('../src/import/data/good-main-stat.json', import.meta.url), 'utf8'))[5]
const tag = (name, value) => ({ name, value })
const feather = (level = 0) => ({
    star: 5, level, position: 'feather', setName: 'EmblemOfSeveredFate',
    mainTag: tag('attackStatic', main.atk[level]),
    normalTags: [tag('critical', .039), tag('criticalDamage', .078), tag('attackPercentage', .058)],
})
const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-10, a + ' != ' + b)

test('三词条羽毛从 +3 先补一条，权重剔除主词条和已有属性，满级概率守恒', () => {
    const item = feather(3)
    const result = enhancementOutcomes(item)
    assert.equal(result.remaining, 5)
    assert.equal(result.nextLevel, 4)
    assert.equal(result.next.length, 24)
    // 两个固定值各 150，其余四个属性各 100。
    assert.deepEqual(Object.fromEntries(result.fourth.map(r => [r.name, r.probability])), {
        lifeStatic: 3/14, defendStatic: 3/14, lifePercentage: 1/7, defendPercentage: 1/7,
        elementalMastery: 1/7, recharge: 1/7,
    })
    near(result.next.find(r => r.name === 'recharge' && r.increment === .0648).probability, 1/28)
    near(result.outcomes.reduce((p, row) => p + row.probability, 0), 1)
    assert.equal(result.mainTag.value, 311)
    assert.equal(item.normalTags.length, 3)
})
const critOnly = { weights: { critical: 7.8 } }
const four = level => ({
    ...feather(level),
    normalTags: [tag('critical', .039), tag('criticalDamage', .078), tag('attackPercentage', .058),
        tag('lifeStatic', level === 20 ? 1793 : 1494)],
})

test('仅剩一次强化时，暴击率四档各占 1/16，保留原评分的概率为 75%', () => {
    const item = four(16)
    const result = analyzePotential(item, critOnly)
    assert.equal(result.remaining, 1)
    assert.equal(result.next.length, 16)
    assert.equal(result.current, 7.8)
    assert.equal(result.min, 7.8)
    assert.equal(result.max, 15.6)
    near(result.expected, (7.8 * 12 + 13.3 + 14 + 14.8 + 15.6) / 16)
    assert.equal(probabilityAtLeast(result.distribution, 15.6), 1/16)
    assert.equal(probabilityAtLeast(result.distribution, 8), 1/4)
    assert.equal(probabilityAtLeast(result.distribution, 15.61), 0)
    for (const row of result.next) {
        assert.equal(row.probability, 1/16)
        assert.equal(row.expected, row.max)
    }
})

test('所有等级均只计算后续四级节点，已知第四条不再随机', () => {
    for (let level = 0; level <= 20; level++) {
        const steps = Math.floor(level / 4)
        const item = feather(level)
        if (steps) item.normalTags.push(tag('lifeStatic', Math.round(298.75 * steps)))
        else item.unactivatedTags = [tag('lifeStatic', 299)]
        const result = analyzePotential(item, critOnly)
        assert.equal(result.remaining, 5 - steps)
        assert.equal(result.nextLevel, steps === 5 ? null : 4 * (steps + 1))
        assert.ok(result.expected >= result.min && result.expected <= result.max)
        near(result.distribution.reduce((n, row) => n + row.probability, 0), 1)
        if (!steps) {
            assert.deepEqual(result.fourth, [{ name: 'lifeStatic', probability: 1 }])
            assert.equal(result.next[0].increment, 298.75)
        }
        if (steps < 5) near(result.next.reduce((n, row) => n + row.probability * row.expected, 0), result.expected)
    }
})

test('满级保持喵喵单件评分，仓库和批量切换角色使用相同规则', () => {
    const item = four(20), first = { character: '雷电将军' }, second = { character: '夜兰' }
    const batch = analyzePotentialBatch([item, four(16)], first)
    for (const mode of [first, second]) {
        const result = analyzePotential(item, mode)
        const current = scoreBuild([item], rankingContext(mode.character)).artifacts[0].score
        assert.deepEqual([result.current, result.min, result.max, result.expected], Array(4).fill(current))
        assert.equal(result.next.length, 0)
        assert.deepEqual(result.distribution, [{ score: current, probability: 1 }])
    }
    assert.notEqual(batch[1].expected, analyzePotential(four(16), second).expected)
    assert.deepEqual(batch, analyzePotentialBatch([item, four(16)], first))
})

test('先累加内部值再舍入，重复路径合并，条件概率归一', () => {
    const item = { ...four(12), normalTags: [tag('critical', .027), tag('criticalDamage', .078),
        tag('attackPercentage', .058), tag('lifeStatic', 1195)] }
    const result = enhancementOutcomes(item)
    const targets = result.outcomes.filter(row => row.normalTags[0].value === .086)
    assert.equal(targets.length, 1)
    near(targets[0].probability, 2 / 256)
    for (const branch of result.next) near([...branch.conditional.values()].reduce((sum, n) => sum + n, 0), 1)
    assert.equal(new Set(result.outcomes.map(row => JSON.stringify(row.rawValues))).size, result.outcomes.length)
})

test('非法等级、低星、重复、主副冲突、无解档位与不合法预览不生成潜力', () => {
    const item = feather()
    for (const change of [{ level: -1 }, { level: 21 }, { star: 4 }, { level: 4 },
        { normalTags: [...item.normalTags, tag('critical', .031)] },
        { unactivatedTags: [tag('attackStatic', 19)] },
        { normalTags: [...item.normalTags, tag('lifeStatic', 7)] }]) {
        assert.throws(() => enhancementOutcomes({ ...item, ...change }), /词条与强化等级不符/)
    }
})

test('10.5% 攻击再加 5.25%，两条 10.49% 路径与一条 10.50% 路径按 2:1 加权', () => {
    const item = four(16)
    item.normalTags[2].value = .105
    item.normalTags[3].value = 1195
    const result = enhancementOutcomes(item)
    assert.equal(result.ambiguous, true)
    const branch = result.next.find(b => b.name === 'attackPercentage' && b.increment === .0525)
    const values = new Map([...branch.conditional].map(([row, mass]) => [row.normalTags[2].value, mass]))
    near(values.get(.157), 2/3)
    near(values.get(.158), 1/3)
    item.normalTags[2].value = .1049
    assert.equal(enhancementOutcomes(item).ambiguous, false)
})

test('充能沙从 +16 到 +20，主属性与四档强化全部按仓库喵喵评分计算', () => {
    const item = { ...four(16), position: 'sand', mainTag: tag('recharge', main.enerRech_[16]) }
    const character = '雷电将军'
    const result = analyzePotential(item, { character })
    const score = piece => scoreBuild([piece], rankingContext(character)).artifacts[0].score
    assert.equal(result.current, score(item))
    assert.equal(result.mainTag.value, .518)
    for (const [i, value] of [.066, .07, .074, .078].entries()) {
        const full = { ...item, level: 20, mainTag: tag('recharge', .518),
            normalTags: [tag('critical', value), ...item.normalTags.slice(1)] }
        assert.equal(result.next[i].expected, score(full))
    }
})

test('初始四条直接强化，只有双暴有效时满级至少命中一次的概率是 31/32', () => {
    const item = feather()
    item.normalTags.push(tag('lifeStatic', 299))
    const mode = { weights: { critical: 7.8, criticalDamage: 7.8 } }
    const result = analyzePotential(item, mode)
    assert.deepEqual(result.fourth, [])
    assert.equal(result.current, 15.6)
    near(probabilityAtLeast(result.distribution, 16), 31 / 32)
    near(result.distribution.reduce((sum, row) => sum + row.probability, 0), 1)
    assert.deepEqual(result, analyzePotential(item, mode))
})

test('元素杯补双暴各占 75/750，批量可复用非相邻的相同条件', () => {
    const cup = { ...feather(), position: 'cup', mainTag: tag('thunderBonus', main.electro_dmg_[0]),
        normalTags: [tag('lifeStatic', 299), tag('attackPercentage', .058), tag('recharge', .065)] }
    // 三个固定值权重共 450，五个普通词条 500，双暴 150，排除已有的 350。
    const batch = analyzePotentialBatch([cup, four(20), { ...cup, id: 7 }], { weights: {} })
    const result = batch[0]
    assert.equal(result.fourth.length, 7)
    assert.equal(result.mainTag.value, .466)
    for (const name of ['critical', 'criticalDamage']) {
        near(result.fourth.find(row => row.name === name).probability, 75 / 750)
    }
    near(result.distribution[0].probability, 1)
    assert.equal(result.expected, 0)
    assert.deepEqual(result, batch[2])
    assert.notEqual(result, batch[2])
})
