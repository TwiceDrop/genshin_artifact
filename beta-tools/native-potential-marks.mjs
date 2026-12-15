import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createNativeMarks } from '../src/native/marks.mjs'
import {
    getMarkClass, rankingContext, scoreBuild, scoreCharacterNames, scoreDetails, scoreRanking
} from '../src/algorithms/artifact-score/score.mjs'

const exe = process.argv[2]
assert(exe, 'node beta-tools/native-potential-marks.mjs <kuutar_core executable>')
const queue = []
const native = createNativeMarks(req => new Promise(resolve => queue.push({req, resolve})))

// Collect IPC calls synchronously, then run them in the same release binary.
function flush() {
    const result = spawnSync(exe, ['--json-lines'], {
        input: queue.map(({req}) => JSON.stringify(req)).join('\n') + '\n',
        encoding: 'utf8', maxBuffer: 32 << 20,
    })
    if (result.error) throw result.error
    assert.equal(result.status, 0, result.stderr)
    const replies = result.stdout.trim().split(/\r?\n/).map(line => JSON.parse(line))
    assert.equal(replies.length, queue.length)
    for (const [index, reply] of replies.entries()) {
        assert(!reply.error, JSON.stringify({ index, error: reply.error, request: queue[index].req.kind }))
        queue[index].resolve(reply)
    }
    return queue.splice(0).length
}

const tag = ([name, value]) => ({ name, value })
const subs = [['critical', .105], ['criticalDamage', .218], ['attackPercentage', .058], ['recharge', .117],
    ['elementalMastery', 23], ['attackStatic', 17], ['lifePercentage', .105], ['lifeStatic', 299],
    ['defendPercentage', .073], ['defendStatic', 23]]
function piece(position, name, value, start) {
    const ordered = [...subs.slice(start), ...subs.slice(0, start)]
    return { position, mainTag: {name, value}, star: 5, level: 20, setName: 'test',
        normalTags: ordered.filter(t => t[0] !== name).slice(0, 4).map(tag) }
}
const damage = [piece('flower', 'lifeStatic', 4780, 0), piece('feather', 'attackStatic', 311, 2),
    piece('sand', 'recharge', .518, 4), piece('cup', 'iceBonus', .466, 0), piece('head', 'critical', .311, 7)]
const healing = [piece('flower', 'lifeStatic', 4780, 6), piece('feather', 'attackStatic', 311, 3),
    piece('sand', 'lifePercentage', .466, 5), piece('cup', 'elementalMastery', 187, 8), piece('head', 'cureEffect', .359, 2)]
const more = [piece('sand', 'defendPercentage', .583, 8), piece('head', 'criticalDamage', .622, 6),
    piece('cup', 'physicalBonus', .583, 0), piece('cup', 'attackPercentage', .466, 9),
    ...['water','fire','rock','wind','thunder','dendro'].map((e, i) => piece('cup', e + 'Bonus', .466, i))]
const inventory = [...damage, ...healing, ...more]
const modes = scoreCharacterNames.map(rankingContext)
modes.push(...['绿剑','护摩','薙刀','西风','弓'].map((_, i) => ({
    name: ['刻晴','胡桃','雷电将军','阿罗夏','甘雨'][i],
    options: { elem: ['electro','pyro','electro','electro','cryo'][i], cons: 6,
        weaponName: ['磐岩结绿','护摩之杖','薙草之稻光','西风长枪','猎人之径'][i],
        weaponAffix: 5, charAttrs: {cpct: 80, cdmg: 180, mastery: 100, recharge: 230},
        artisSets: i === 4 ? ['冰套'] : ['绝缘'] }
})))

// These choices cross the existing static rule thresholds. The native
// request carries the original template, with no JS adjustment to its weights.
const high = { cpct: 80, cdmg: 150, hp: 42000, mastery: 550, recharge: 260 }
const conditional = scoreCharacterNames.map(label => {
    const context = rankingContext(label)
    return { ...context, options: { ...context.options, charAttrs: high, cons: 6,
        artisSets: ['影中沉凝的幻灭'], weaponName: '护摩之杖', weaponAffix: 3 } }
})
const weapons = [
    ['芙宁娜','西风剑'], ['芙宁娜','苍古自由之誓'], ['芙宁娜','圣显之钥'], ['芙宁娜','岩峰巡歌'],
    ['莫娜','讨龙英杰谭'], ['莫娜','西风秘典'], ['夜兰','若水'], ['赛诺','赤沙之杖'], ['兹白','息燧之笛'],
    ['哥伦比娅','帷间夜曲'], ['菲林斯','血染荒城'], ['闲云','鹤鸣余音'], ['那维莱特','万世流涌大典'],
].map(([name,weaponName]) => ({name,options:{cons:4,weaponName,charAttrs:high,artisSets:['影中沉凝的幻灭']}}))
const hpBuild = [...healing.slice(0,3),piece('cup','lifePercentage',.466,0),piece('head','lifePercentage',.466,2)]

async function build(items, context) {
    const old = scoreBuild(items, context)
    const actual = await native.build(items, context)
    const artifacts = actual.artifacts.map(({pos, score, grade}) => ({pos, score, grade}))
    assert.deepEqual({...actual, artifacts}, old, 'build ' + context.name)
    for (const [i, a] of actual.artifacts.entries()) {
        const {main, subs} = scoreDetails(items.filter(Boolean)[i], context, items)
        assert.deepEqual({main: a.main, subs: a.subs}, {main, subs}, 'detail ' + context.name + ' ' + i)
    }
}
async function verify(context) {
    const old = inventory.map(item => {
        const score = scoreBuild([item], context).artifacts[0].score
        return { item, score, grade: getMarkClass(score) }
    }).sort((a, b) => b.score - a.score)
    const actual = await native.inventory(inventory, context)
    assert.deepEqual(actual, old, 'inventory ' + context.name)
}
async function replacement(context) {
    const item = more[0]
    const actual = await native.details(item, context, damage)
    assert.deepEqual(actual, scoreDetails(item, context, damage), 'replacement ' + context.name)
}
async function ranking(item) {
    const expected = scoreRanking(item)
    const actual = await native.ranking(item)
    assert.deepEqual(actual, { ...expected, grade: getMarkClass(expected.score),
        characters: expected.characters.map(row => ({...row, grade: getMarkClass(row.score)})) }, item.mainTag.name)
}

const cases = [...modes.flatMap(context => [build(damage, context), build(healing, context),
    replacement(context), verify(context)]), ...inventory.map(ranking),
    build([], modes[0]), build([null, damage[0]], modes[0]), build(Array(5).fill(damage[0]), modes[0]),
    build(damage, { name: '未知角色' })]
cases.push(...conditional.flatMap(context => [build(damage, context), build(healing, context)]),
    ...weapons.map(context => build(damage, context)), build(hpBuild, {name:'迪希雅',options:{charAttrs:{hp:40001}}}),
    build([more[3]],{name:'杜林',options:{cons:1}}),
    build(damage,{name:'爱可菲',options:{weapon:{bonusKey:'recharge'},charAttrs:{recharge:210}}}))
const requests = flush()
await Promise.all(cases)
console.log(JSON.stringify({ templates: scoreCharacterNames.length, profiles: modes.length, inventory: inventory.length, requests }))
