import test from 'node:test'
import assert from 'node:assert/strict'
import { characterScoreProfiles, rankingContext, scoreCharacterNames, selectedScoreProfile } from '../src/algorithms/artifact-score/score.mjs'
import { calcArtifactScore } from '../src/algorithms/artifact-score/vendor/miao.mjs'

// One full roll each of ATK%, ER, CR and EM.
const flower = { pos: 0, mainKey: 'hpPlus', mainValue: 4780, subs: { atk: 5.8275, recharge: 6.475, cpct: 3.885, mastery: 23.31 } }

test('安娜丝塔夏、达妮卡和瓦列里的佩戴评分与仓库排名使用相同的默认模板', () => {
    const rows = characterScoreProfiles(flower).flat()
    for (const [name, element, base, expected] of [
        ['安娜丝塔夏', 'cryo', {hp:13640.94, atk:436.56, def:833.88}, 25.3],
        ['达妮卡', 'electro', {hp:13968.85, atk:413.12, def:831.41}, 17.9],
        ['瓦列里', 'electro', {hp:10696.97, atk:319.9, def:751.62}, 17.8],
    ]) {
        const context = rankingContext(name)
        assert.equal(scoreCharacterNames.filter(label => label === name).length, 1, name)
        const { profile } = selectedScoreProfile(context, [flower])
        assert.equal(profile.element, element)
        assert.deepEqual(profile.base, base)
        assert.deepEqual(rows.filter(([label]) => label === name), [[name, profile]])
        assert.equal(calcArtifactScore(name, [flower], context.options).totalScore, expected, name)
    }
})

test('达妮卡的战斗模板在双暴分达到 240 时启用，一命独立调整充能权重', () => {
    for (const [cons, cdmg, title] of [
        [0, 139.9, '通用'], [0, 140, '战斗'], [1, 139.9, '高配'], [1, 140, '高配|战斗'],
    ]) {
        const result = calcArtifactScore('达妮卡', [flower], {cons, charAttrs:{cpct:50, cdmg}})
        assert.equal(result.title, '达妮卡-' + title)
    }
})
