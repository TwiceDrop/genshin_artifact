import test from 'node:test'
import assert from 'node:assert/strict'
import {api, read, sum} from '../beta-tools/runtime.mjs'
import {fixture, optimizer} from '../beta-tools/interface-audit-7108.mjs'
import {availableCharacterBuffs, bindBuffConfig, groupCharacterBuffs} from '../src/algorithms/buff-groups/index.mjs'
import {singleHitBuffs} from '../beta-data/single-hit-damage.mjs'

const name = 'NilouC2'
const buff = (hydro = true, dendro = true) => ({name, config: {NilouC2: {hydro, dendro}}})

test('妮露二命才可选星天的花雨，两个减抗默认开启且可单独调整', () => {
    const catalog = read('src/assets/_gen_buff.js')
    const owners = read('src/algorithms/buff-groups/ownership.json')
    const group = groupCharacterBuffs(Object.values(catalog), owners).find(g => g.character === 'Nilou')
    const available = constellation => availableCharacterBuffs(group.buffs, owners, {constellation}).map(row => row.name)
    assert.deepEqual(available(1), ['NilouTalent1', 'NilouTalent2'])
    assert.deepEqual(available(2), ['NilouTalent1', 'NilouTalent2', name])
    assert.deepEqual(bindBuffConfig(catalog[name], {constellation: 2}), buff().config)
    assert.deepEqual(bindBuffConfig(catalog[name], {constellation: 2}, buff(false).config), buff(false).config)
})

const near = (a, b) => assert.ok(Math.abs(a-b) < 1e-8 * Math.max(1, Math.abs(b)), `${a} != ${b}`)
// Default enemy starts at 10% RES. At -25%, only half the negative resistance applies.
const ratio = 1.125 / 0.9
const hit = x => api.CalculatorInterface.get_damage_analysis(x, null)
const bloom = x => api.CalculatorInterface.get_transformative_damage(x).bloom

test('星天的花雨按元素合并触发，重复、停用和未触发互不干扰', () => {
    const values = entries => singleHitBuffs(entries, {name: 'Barbara'}).values
    const water = buff(true, false), grass = buff(false, true)
    assert.deepEqual(values([buff(false, false)]), {})
    assert.deepEqual(values([water, water]), {ResMinusHydro: .35})
    assert.deepEqual(values([grass, {...water, lock: true}]), {ResMinusDendro: .35})
    assert.deepEqual(values([water, grass]), {ResMinusHydro: .35, ResMinusDendro: .35})
    assert.deepEqual(values([grass, water, buff()]), values([buff()]))
    assert.deepEqual(values([{name, config: {NilouC2:{}}}]), values([buff()]))
})

test('真实内核按命中元素减抗，普通绽放读取草抗，其他元素不变', () => {
    for (const [recipient, element] of [['Barbara', 'hydro'], ['Nahida', 'dendro'], ['Klee', 'pyro']]) {
        const x = fixture(recipient)
        const baseline = hit(x).normal.expectation
        const seeds = bloom(x)
        const panel = api.CommonInterface.get_attribute(x)
        for (const [entries, water, grass] of [
            [[buff(false, false)], false, false], [[buff(true, false)], true, false],
            [[buff(false, true)], false, true], [[buff(), buff()], true, true],
            [[buff(true, false), buff(false, true)], true, true], [[{...buff(), lock: true}], false, false],
        ]) {
            const input = {...x, buffs: entries}
            const applies = (element === 'hydro' && water) || (element === 'dendro' && grass)
            const result = hit(input)
            near(sum(result.res_minus), applies ? .35 : 0)
            near(result.normal.expectation, baseline * (applies ? ratio : 1))
            near(bloom(input), seeds * (grass ? ratio : 1))
            assert.deepEqual(api.CommonInterface.get_attribute(input), panel)
        }
    }
})

test('哥伦比娅直接月绽放按草抗结算，DSL、两种配装算法及词条收益一致', () => {
    const x = fixture('Columbina')
    x.skill.index = 4
    const source = 'dmg hit = Columbina.MoondewCleanse\nresult = hit.direct_moonbloom.e'
    Object.assign(x.target_function, {use_dsl: true, dsl_source: source})
    const baseline = hit(x).direct_moonbloom.expectation
    const gains = input => api.BonusPerStat.bonus_per_stat({...input, tf: input.target_function, artifacts_config: null})
    const original = gains(x)
    assert.ok(original.elemental_mastery[0] > 0)
    for (const [entries, factor] of [
        [[buff(true, false)], 1],
        [[buff(false, true), buff(false, true)], ratio],
        [[buff(true, false), buff(false, true)], ratio],
    ]) {
        const input = {...x, buffs: entries}
        const expected = baseline * factor
        near(hit(input).direct_moonbloom.expectation, expected)
        const dsl = api.DSLInterface.run(source + '\nprint(result)', input, input.artifacts)
        assert.equal(dsl.is_error, false, dsl.error_msg)
        near(Number(dsl.output.trim().replace(/^MONA: /, '')), expected)
        for (const algorithm of ['Naive', 'AStar']) {
            const [best] = api.OptimizeSingleWasm.optimize({...optimizer(input), algorithm}, input.artifacts)
            near(best.value, expected)
        }
        // A constant resistance multiplier cancels from relative stat gains.
        const updated = gains(input)
        for (const stat of ['hp', 'elemental_mastery']) near(updated[stat][0], original[stat][0])
    }
})
