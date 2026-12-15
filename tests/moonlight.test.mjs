import test from 'node:test'
import assert from 'node:assert/strict'
import {api, sum} from '../beta-tools/runtime.mjs'
import {prepareLunarEquipmentBuffs} from '../beta-data/lunar-equipment-rules.mjs'
import {fixture, optimizer} from '../beta-tools/interface-audit-7108.mjs'
import {singleSearchArtifactConfig} from '../src/algorithms/single-artifact-effects.mjs'

const spin = 'SpinMoonSerenade'
const realm = 'RealmMirrorNight'
const buff = (name, params = {}) => ({name, config: {[name]: params}})
const lauma = buff('LaumaTalent1', {em: 750})
function example(set, teammates) {
    const x = fixture('Columbina')
    x.skill.index = 4
    x.target_function.use_dsl = true
    x.target_function.dsl_source = 'dmg hit = Columbina.MoondewCleanse\nresult = hit.direct_moonbloom.e'
    x.buffs = teammates
    x.artifact_config = singleSearchArtifactConfig({}, 'Columbina', teammates)
    x.artifacts.forEach((a, i) => { a.set_name = i < 4 ? set : 'Scholar' })
    return x
}

const damage = x => api.CalculatorInterface.get_damage_analysis(x, null)
const mastery = x => sum(api.CommonInterface.get_attribute(x).elemental_mastery)
function moonBonus(x) {
    const {enhance_moon_reaction_compose: sources} = damage(x)
    return [spin, realm, '纺月的夜歌4', '穹境示现之夜4'].reduce((n, k) => n + (sources[k] ?? 0), 0)
}

test('满辉自动识别菈乌玛，队友纺月提供120精通，自身穹境按四件追加10%', () => {
    const x = example(realm, [lauma, buff(spin)])
    const solo = example(realm, [lauma])
    assert.equal(mastery(x) - mastery(solo), 120)
    assert.equal(moonBonus(x), 0.2)
    x.artifacts[3].set_name = 'Adventurer'
    assert.equal(moonBonus(x), 0.1)
})

test('穹境第四件胜过多16精通的散件，A* 和穷举均按实际月辉排名', () => {
    const x = example(realm, [lauma, buff(spin)])
    // Cap crit rate for both choices so only the extra moonlight type can win.
    for (const a of x.artifacts) a.sub_stats.push(['CriticalRate', .2])
    const alternative = structuredClone(x.artifacts)
    const cup = alternative[3]
    cup.id = 6
    cup.set_name = 'Adventurer'
    cup.sub_stats[1][1] = 36
    const best = damage(x).direct_moonbloom.expectation
    const runnerUp = damage({...x, artifacts: alternative}).direct_moonbloom.expectation
    const withoutSecondType = example(realm, [lauma, buff(realm), buff(spin, {rate: 0, mode: 2})])
    withoutSecondType.artifacts = x.artifacts
    assert.ok(damage(withoutSecondType).direct_moonbloom.expectation < runnerUp)
    assert.ok(best > runnerUp)
    for (const algorithm of ['Naive', 'AStar']) {
        const [first] = api.OptimizeSingleWasm.optimize({...optimizer(x), algorithm}, [...alternative, x.artifacts[3]])
        assert.equal(first.goblet, 4)
        const [second] = api.OptimizeSingleWasm.optimize({...optimizer(x), algorithm}, alternative)
        assert.equal(second.goblet, 6)
        assert.ok(Math.abs(first.value - best) < 1e-8)
        assert.ok(Math.abs(second.value - runnerUp) < 1e-8)
    }
})

test('自定义套装配置不再拦截队友，月兆手选作用于两种月辉，停用后恢复', () => {
    const x = example(realm, [lauma, buff(spin, {mode: 1})])
    x.artifact_config = {
        config_spin_moon_serenade: {moon_state: 2, moon_reaction_bonus: 1},
        config_realm_mirror_night: {moon_state: 2, moon_reaction_bonus: 1},
    }
    const off = {...x, buffs: [lauma, {...buff(spin), lock: true}]}
    assert.equal(mastery(x) - mastery(off), 60)
    assert.equal(moonBonus(off), .1)
    assert.equal(moonBonus(x), .2)
    const disabled = {...x, buffs: [lauma, buff(spin, {mode: 0})]}
    assert.equal(moonBonus(disabled), 0)
    assert.equal(mastery(disabled), mastery(off))
})

test('重复纺月不重复加精通，反向搭配、旧预设总数和预编译输入保留', () => {
    const x = example(spin, [lauma])
    const em = mastery(x)
    for (const extra of [[buff(spin), buff(spin)], [buff(realm)], [buff(realm), buff(spin)]]) {
        const y = example(spin, [lauma, ...extra])
        assert.equal(mastery(y), em)
        assert.equal(moonBonus(y), extra.some(b => b.name === realm) ? .2 : .1)
    }
    const old = buff(spin, {rate: .2, mode: 1})
    const before = structuredClone(old)
    for (const teammate of [old, prepareLunarEquipmentBuffs([old])[0]]) {
        const y = example(realm, [lauma, teammate])
        assert.equal(mastery(y) - mastery(example(realm, [lauma])), 60)
        assert.equal(moonBonus(y), .2)
    }
    assert.deepEqual(old, before)
})

test('初辉、满辉、停用与旧预设：月兆按不同角色计算，纺月和穹境各只算一次', () => {
    const alone = example(realm, [])
    const lunar = example(realm, [buff(spin)])
    assert.equal(mastery(lunar) - mastery(alone), 60)
    assert.equal(moonBonus(lunar), .2)
    const inactive = example(realm, [buff(spin, {effect_active: false})])
    assert.equal(mastery(inactive), mastery(alone))
    assert.equal(moonBonus(inactive), .1)
    const old = example(realm, [lauma, buff(spin, {mode: 2, rate: .1})])
    old.artifact_config.config_realm_mirror_night.moon_reaction_bonus = 0
    assert.equal(moonBonus(old), .2)
    const oldDouble = example(realm, [lauma, buff(realm)])
    oldDouble.artifact_config.config_realm_mirror_night.moon_reaction_bonus = 2
    assert.equal(moonBonus(oldDouble), .2)
    oldDouble.artifacts[3].set_name = 'Adventurer'
    assert.equal(moonBonus(oldDouble), .1)
})

test('旧纺月的零精通不清空自身穹境暴击，队友穹境不向其他角色传递暴击', () => {
    const crit = x => api.CommonInterface.get_attribute(x).critical['穹境示现之夜4'] ?? 0
    const old = example(realm, [lauma, buff(spin, {mode: 0, rate: .1})])
    assert.equal(crit(old), .3)
    assert.equal(moonBonus(old), .2)
    assert.equal(mastery(old), mastery(example(realm, [lauma])))
    assert.equal(crit(example(spin, [lauma, buff(realm)])), 0)
    assert.equal(crit(example(realm, [lauma, buff(realm, {mode: 1})])), .15)
})

test('无队友月辉时也按四件套月兆生效，旧零层不再隐藏地关闭效果', () => {
    const x = example(realm, [lauma])
    x.artifact_config.config_realm_mirror_night.moon_reaction_bonus = 0
    assert.equal(moonBonus(x), .1)
    x.artifact_config.config_realm_mirror_night = {moon_state: 0, moon_reaction_bonus: 1}
    assert.equal(moonBonus(x), 0)
})
