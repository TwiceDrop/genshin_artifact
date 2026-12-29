import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import characters from '../src/assets/_gen_character.js'
import { buffData as metadata } from '../src/assets/buff.js'
import weapons from '../src/assets/_gen_weapon.js'
import { simpleWeapon } from '../src/algorithms/simple-weapon-effects.mjs'
import { simpleArtifactConfig } from '../src/algorithms/simple-artifact-effects.mjs'
import { simpleScene, representativeHits, companions, companionEffects, bindCompanion, simulatedGear, fourPiece, improvement } from '../src/algorithms/simple-calculation.mjs'
import { prepareCompanion, simpleInput } from '../src/native/simple-calculation.mjs'
import { single } from '../src/native/single.mjs'
import { nativeInput } from '../src/native/input.mjs'
import { nativeRequest } from '../src/native/client.mjs'
import { optimizeWithBaseline } from '../src/native/optimize.mjs'
import { generateDsl } from '../src/algorithms/dsl-generator.mjs'

const read = path => JSON.parse(readFileSync(new URL(path, import.meta.url)))
const names = read('../beta-data/dsl-skill-names.json')
const { inventory, input } = read('../docs/specs/native-rust-kernel/baseline/search.json')
const gear = inventory.filter((_, i) => i % 4 === 0)
const defaults = (name, fields) => fields.length ? { [name]: Object.fromEntries(fields.map(f => [f.name, f.default])) } : 'NoConfig'
function member(name, constellation = 0) {
    const meta = characters[name]
    const character = { ...input.character, name, constellation, params: defaults(name, meta.config) }
    const weapon = { ...input.weapon, name: { Bow: 'HuntersBow', Sword: 'DullBlade', Claymore: 'WasterGreatsword',
        Catalyst: 'ApprenticesNotes', Polearm: 'BeginnersProtector' }[meta.weapon] }
    return { name, character, weapon, gear, preset: 'fixture' }
}
function scenario(name, team = [], target = member(name), config = defaults(name, characters[name].configSkill)) {
    return { ...simpleScene(target.character, team, characters, names, { config }), weapon: target.weapon }
}

test('目标反应与队友绘卷各自判断，优先给目标元素，未触发不拦截', () => {
    const pyro = member('Xiangling')
    const hydro = member('Vodyanitsa')
    const ice = member('Shenhe')
    const scroll = (name, plan) => companionEffects({ ...member(name), set: 'ScrollOfTheHeroOfCinderCity' },
        plan).effects.find(e => e.id === 'ScrollOfTheHeroOfCinderCity4')?.config
    const plan = scenario('Neuvillette', [hydro, pyro, member('KaedeharaKazuha')])
    assert.equal(plan.entry.reaction, 'vaporize')
    assert.deepEqual(scroll('Vodyanitsa', plan), { elements: ['Hydro', 'Pyro'], rate1: 1, rate2: 0 })
    assert.deepEqual(scroll('KaedeharaKazuha', scenario('Ganyu', [pyro, member('KaedeharaKazuha')])),
        { elements: ['Anemo', 'Cryo'], rate1: 1, rate2: 0 })
    assert.equal(scroll('Vodyanitsa', scenario('Neuvillette', [hydro])), undefined)
    assert.equal(scenario('HuTao', [hydro, ice]).entry.reaction, 'vaporize')
    assert.equal(scenario('HuTao', [ice]).entry.reaction, 'melt')
    for (const set of ['SongOfDaysPast', 'SpinMoonSerenade', 'RealmMirrorNight', 'HeavensGift', 'HeartOfTheFurnace']) {
        assert.deepEqual(companionEffects({ ...hydro, set }, plan).effects, companionEffects(hydro, plan).effects)
    }
})

test('穿戴者只按实际队伍取条件，忽略专业模式残留开关，弹弓默认及时命中', () => {
    const amber = scenario('Amber', [member('Xingqiu'), member('Bennett'), member('Xiangling')])
    const saved = { name: 'Slingshot', params: { Slingshot: { is_effect: false, rate: 0 } } }
    assert.deepEqual(simpleWeapon(saved, 'Amber', amber).params.Slingshot, { is_effect: true, rate: 1 })
    assert.equal(saved.params.Slingshot.is_effect, false)
    assert.deepEqual(simpleWeapon({ name: 'JadeVista' }, 'Amber', amber).params.JadeVista,
        { same_count: 2, diff_count: 1, rate: 1 })
    const mono = scenario('Amber', [member('Bennett'), member('Xiangling')])
    assert.deepEqual(simpleWeapon({ name: 'TheFirstGreatMagic' }, 'Amber', mono).params.TheFirstGreatMagic,
        { same_count: 3, diff_count: 0 })
    assert.equal(simpleWeapon({ name: 'WindblumeOde' }, 'Amber', mono).params.WindblumeOde.rate, 1)
    assert.equal(simpleWeapon({ name: 'SilvershowerHeartstrings' }, 'Amber', amber)
        .params.SilvershowerHeartstrings.stack3_rate, 0)
    const sets = simpleArtifactConfig({}, 'Amber', amber)
    assert.deepEqual(sets.config_gilded_dreams, { same_count: 2, diff_count: 1, rate: 1 })
    assert.equal(sets.config_lavawalker.rate, 0)
    assert.equal(sets.config_vourukashas_glow.stack, 0)
    assert.equal(simpleArtifactConfig({}, 'Ganyu', scenario('Ganyu', [member('Xingqiu')])).config_blizzard_strayer.critical_bonus, 0.4)
    assert.equal(simpleArtifactConfig({}, 'Kaeya', scenario('Kaeya')).config_desert_pavilion_chronicle.rate, 0)
    const support = member('KaedeharaKazuha')
    support.weapon.name = 'XiphosMoonlight'
    const plan = companionEffects(support, scenario('Neuvillette', [support]))
    assert.deepEqual(plan.fields, ['elemental_mastery'])
    const bound = bindCompanion({ ...support, ...plan, values: { elemental_mastery: 900 } }, metadata)
    assert.deepEqual(bound.find(b => b.name === 'XiphosMoonlight').config.XiphosMoonlight, { em: 900, refine: 1 })
})

test('白辰之环只增益穿戴者触发的雷反应双方，不给无关的风岩角色加伤', () => {
    function grant(target, source, ...others) {
        const support = member(source)
        support.weapon.name = 'HakushinRing'
        const scene = scenario(target, [support, ...others.map(name => member(name))])
        return companionEffects(support, scene).effects.find(e => e.id === 'HakushinRing')?.config.element
    }
    assert.equal(grant('Wanderer', 'Lisa', 'Xingqiu'), undefined)
    assert.equal(grant('Zhongli', 'Lisa', 'Xingqiu'), undefined)
    assert.equal(grant('Keqing', 'Lisa'), undefined)
    assert.equal(grant('Xingqiu', 'Lisa'), 'Hydro')
    assert.equal(grant('Nahida', 'Lisa'), 'Dendro')
    assert.equal(grant('Keqing', 'Sucrose'), 'Electro')
    assert.equal(grant('Wanderer', 'Sucrose', 'Lisa'), 'Anemo')
    assert.equal(grant('HuTao', 'Sucrose', 'Lisa'), undefined)
})

test('简化武器按本次命中区分战技窗口、零能量、下落与首次月绽放', () => {
    const conditions = (name, weapon, team = []) =>
        simpleWeapon({ name: weapon }, name, scenario(name, team)).params[weapon]
    assert.deepEqual(conditions('Skirk', 'Azurelight'), { after_skill: true, zero_energy: true })
    assert.equal(conditions('KamisatoAyaka', 'Azurelight').zero_energy, false)
    assert.equal(conditions('Zibai', 'LightbearingMoonshard').extra_active, true)
    assert.equal(conditions('Albedo', 'LightbearingMoonshard').extra_active, false)
    assert.deepEqual(conditions('Varesa', 'VividNotions'), { rate1: 1, rate2: 1 })
    assert.deepEqual(conditions('Wanderer', 'VividNotions'), { rate1: 0, rate2: 0 })
    assert.deepEqual(conditions('Wanderer', 'SolarPearl'), { rate1: 0, rate2: 1 })
    assert.deepEqual(conditions('Lisa', 'SolarPearl'), { rate1: 1, rate2: 0 })
    const reliquary = conditions('Nefer', 'ReliquaryOfTruth', [member('Xingqiu')])
    assert.equal(reliquary.false_secret_active, true)
    assert.equal(reliquary.true_moon_active, false)
    assert.equal(conditions('Xianyun', 'CranesEchoingCall').rate, 0)
})

test('简化队友武器区分下落前置命中、星扩散和星超导', () => {
    function grants(target, source, weapon, effect = weapon) {
        const support = member(source)
        support.weapon.name = weapon
        return companionEffects(support, scenario(target, [support])).effects.some(e => e.id === effect)
    }
    assert.ok(grants('Xiao', 'Xianyun', 'CranesEchoingCall'))
    assert.ok(grants('Gaming', 'Varesa', 'CranesEchoingCall'))
    assert.ok(!grants('Xiao', 'Mona', 'CranesEchoingCall'))
    assert.ok(!grants('Wanderer', 'Xianyun', 'CranesEchoingCall'))
    const refrain = (target, source) => grants(target, source, 'BreezeborneRefrain', 'BreezeborneRefrainSupport')
    assert.ok(refrain('Vesna', 'Ganyu'))
    assert.ok(refrain('Sandrone', 'Fischl'))
    assert.ok(!refrain('Vesna', 'Diona'))
    assert.ok(!refrain('Wanderer', 'Ganyu'))
})

test('简化武器条件符合目录的字段、类型和取值范围', () => {
    for (const name of Object.keys(representativeHits)) {
        const plan = scenario(name, ['Xingqiu', 'Yelan', 'Vodyanitsa', 'Zhongli'].filter(n => n !== name).slice(0, 3).map(n => member(n)))
        for (const weapon of Object.values(weapons).filter(w => w.type === characters[name].weapon && w.configs?.length)) {
            const fields = simpleWeapon({ name: weapon.name }, name, plan).params[weapon.name]
            assert.deepEqual(Object.keys(fields), weapon.configs.map(f => f.name), weapon.name)
            for (const field of weapon.configs) {
                const value = fields[field.name]
                const label = [name, weapon.name, field.name, value].join(' ')
                assert.equal(typeof value, typeof field.default, label)
                if (field.min != null) assert.ok(value >= field.min, label)
                if (field.max != null) assert.ok(value <= field.max, label)
            }
        }
    }
})

test('常用命中按突破和队伍元素计层，固定满愿力和满战意，不改预设', () => {
    const hydro = member('Neuvillette')
    const team = ['Yelan', 'KaedeharaKazuha', 'Zhongli'].map(name => member(name))
    const stacks = () => scenario('Neuvillette', team, hydro).skill.config.Neuvillette.talent1_stack
    hydro.character.level = 20
    assert.equal(stacks(), 0)
    hydro.character.ascend = true
    assert.equal(stacks(), 2)
    hydro.character.constellation = 1
    assert.equal(stacks(), 3)
    team[0] = member('Xiangling')
    assert.equal(stacks(), 3)
    team[2] = member('Sucrose')
    hydro.character.constellation = 0
    assert.equal(stacks(), 2)

    const mavuika = member('Mavuika')
    mavuika.character.params.Mavuika.fighting_spirit = 100
    const burst = scenario('Mavuika', [], mavuika, { Mavuika: { after_q: false } })
    assert.equal(burst.character.params.Mavuika.fighting_spirit, 200)
    assert.equal(burst.entry.params.after_q, true)
    assert.equal(mavuika.character.params.Mavuika.fighting_spirit, 100)
    const raiden = scenario('RaidenShogun', [], member('RaidenShogun'),
        { RaidenShogun: { resolve_stack: 0, under_e: false } })
    assert.deepEqual(raiden.skill.config.RaidenShogun, { resolve_stack: 60, under_e: true })
    assert.match(raiden.goal.dsl_source, /resolve_stack: 60/)
})

test('代表命中区分后台、快照、突破与受益范围，无须填写时序', () => {
    const effects = (target, name, c = 0) => {
        const support = member(name, c)
        return companionEffects(support, scenario(target, [support])).effects.map(e => e.id)
    }
    for (const target of ['Xingqiu', 'Yelan', 'Xiangling', 'Fischl']) {
        if (target !== 'Yelan') assert.ok(!effects(target, 'Yelan', 4).includes('YelanTalent2'))
        assert.ok(!effects(target, 'KaedeharaKazuha', 2).includes('KaedeharaKazuhaC2'))
        assert.equal(effects(target, 'Bennett', 1).includes('BennettQ'), ['Xiangling', 'Fischl'].includes(target))
    }
    assert.deepEqual(effects('HuTao', 'Bennett'), [])
    assert.deepEqual(effects('HuTao', 'Bennett', 1), ['BennettQ'])
    assert.deepEqual(effects('Neuvillette', 'Yelan', 4), ['YelanTalent2', 'YelanC4'])
    assert.deepEqual(effects('Xingqiu', 'Vodyanitsa', 2), ['VodyanitsaE', 'VodyanitsaA4', 'VodyanitsaC1'])
    assert.ok(effects('Xingqiu', 'Vodyanitsa', 6).includes('VodyanitsaC2'))
    assert.ok(effects('Ganyu', 'Vodyanitsa', 2).includes('VodyanitsaC2'))
    for (const name of ['KamisatoAyaka', 'Keqing']) {
        const target = member(name)
        target.character.level = 60
        assert.equal(scenario(name, [], target).character.params[name].talent2_rate, 0)
        target.character.ascend = true
        assert.equal(scenario(name, [], target).character.params[name].talent2_rate, 1)
        assert.equal(target.character.params[name].talent2_rate, 0)
    }
    assert.equal(scenario('Ganyu').entry.params.talent1_rate, 1)
    assert.deepEqual(scenario('Zhongli').selfBuffs.map(b => b.name), ['ZhongliShield'])
    for (const name of ['KaedeharaKazuha', 'Sucrose']) {
        const support = { ...member(name, 6), set: 'ViridescentVenerer' }
        const plan = companionEffects(support, scenario('Keqing', [support]))
        assert.deepEqual(plan.effects.filter(e => e.config.element).map(e => e.config.element), ['Electro', 'Electro'])
        assert.ok(!companionEffects(support, scenario('Zhongli', [support])).effects.some(e => e.config.element))
    }
})

test('单敌不会触发赛索斯四命，欧洛伦显象超感不吃爆发或战技增益', () => {
    const sethos = member('Sethos', 4)
    const vape = scenario('HuTao', [member('Xingqiu'), sethos])
    assert.equal(vape.entry.reaction, 'vaporize')
    assert.ok(!companionEffects(sethos, vape).effects.some(e => e.id === 'SethosC4'))

    const raiden = member('RaidenShogun')
    const burst = scenario('Ororon', [raiden])
    assert.equal(burst.entry.index, 10)
    assert.ok(companionEffects(raiden, burst).effects.some(e => e.id === 'RaidenShogunE'))
    const sigewinne = member('Sigewinne')
    const passive = scenario('Ororon', [raiden, sigewinne])
    assert.equal(passive.entry.index, 11)
    assert.ok(!companionEffects(raiden, passive).effects.some(e => e.id === 'RaidenShogunE'))
    assert.ok(!companionEffects(sigewinne, passive).effects.some(e => e.id === 'BaseDmg'))
})

test('羽毛按这一击的伤害类型、命座和队伍判断，只收集真正需要的面板', () => {
    const cook = member('Escoffier', 2)
    const team = [cook, member('Yelan'), member('Xingqiu')]
    const plan = companionEffects(cook, scenario('KamisatoAyaka', team))
    assert.deepEqual(plan.fields, ['atk'])
    assert.deepEqual(plan.effects.map(e => e.id), ['EscoffierTalent3', 'EscoffierC1', 'EscoffierC2'])
    assert.equal(plan.effects[0].config.hydro_cryo_count, 3)
    const hydro = companionEffects(cook, scenario('Neuvillette', team))
    assert.deepEqual(hydro.fields, [])
    assert.deepEqual(hydro.effects.map(e => e.id), ['EscoffierTalent3'])
    assert.deepEqual(companionEffects(cook, scenario('Ganyu', [cook])).effects.map(e => e.id),
        ['EscoffierTalent3', 'EscoffierC2'])
    assert.deepEqual(companionEffects(member('Layla', 3), scenario('Ganyu')).fields, [])
    assert.deepEqual(companionEffects(member('Layla', 4), scenario('Ganyu')).fields, ['hp'])
    assert.deepEqual(companionEffects(member('Layla', 4), scenario('KamisatoAyaka')).fields, [])
})

test('同一生命值只问一次，命座与来源绑定，指定套装保留原词条', () => {
    const source = { ...member('Vodyanitsa', 1), set: 'NoblesseOblige' }
    const plan = companionEffects(source, scenario('Ganyu', [source]))
    assert.deepEqual(companionEffects(member('Vodyanitsa'), scenario('HuTao')).fields, [])
    assert.deepEqual(companionEffects(member('Bennett'), scenario('Yelan')).fields, [])
    assert.deepEqual(plan.fields, ['hp'])
    const buffs = bindCompanion({ ...source, ...plan, values: { hp: 42000 } }, metadata)
    assert.deepEqual(buffs.find(b => b.name === 'VodyanitsaC1').config.VodyanitsaC1, { hp: 42000, constellation: 1 })
    assert.equal(buffs.find(b => b.name === 'VodyanitsaA4').config.VodyanitsaA4.hp, 42000)
    const swapped = simulatedGear(gear, source.set)
    assert.equal(fourPiece(swapped), 'NoblesseOblige')
    assert.deepEqual(swapped.map(p => p.sub_stats), gear.map(p => p.sub_stats))
    assert.equal(gear[0].set_name, 'GladiatorsFinale')
    assert.deepEqual(companionEffects(member('Zhongli'), scenario('HuTao')).fields, [])
    assert.deepEqual(improvement(80000,100000), { delta: 20000, percent: 25 })
    assert.equal(improvement(0,100).percent, null)
})

const binary = process.env.KUUTAR_NATIVE_BIN
function connectNative(t) {
    globalThis.isTauri = true
    globalThis.window = { crypto }
    mockIPC((_, { request }) => JSON.parse(execFileSync(binary, { input: JSON.stringify(request) })))
    t.after(() => { clearMocks(); delete globalThis.window; delete globalThis.isTauri })
}

test('简化武器的八组代表命中与独立原生对照一致', { skip: !binary }, async t => {
    connectNative(t)
    function wield(name, weapon) {
        const source = member(name)
        if (weapon) source.weapon.name = weapon
        return source
    }
    for (const [name, weapon, companions, expected] of [
        ['Wanderer', null, [wield('Lisa', 'HakushinRing'), member('Xingqiu')], '1820.79'],
        ['Vesna', null, [wield('Ganyu', 'BreezeborneRefrain')], '12323.73'],
        ['Xiao', null, [wield('Xianyun', 'CranesEchoingCall')], '17563.68'],
        ['Varesa', 'VividNotions', [], '27662.49'],
        ['Skirk', 'Azurelight', [], '8406.08'],
        ['Nefer', 'ReliquaryOfTruth', [member('Xingqiu')], '2375.88'],
        ['Zibai', 'LightbearingMoonshard', [member('Xingqiu')], '20885.69'],
        ['Wanderer', 'SolarPearl', [], '3398.10'],
    ]) {
        const scene = scenario(name, companions, wield(name, weapon))
        const team = await Promise.all(companions.map(source => prepareCompanion(source, scene, {})))
        const profile = await simpleInput(scene, team, metadata, null, {}, 'Any')
        assert.equal((await single.targetScore(profile, gear)).toFixed(2), expected, name)
    }
})

test('炉火看穿戴者的直伤或反应资格，区分星扩散和星超导', () => {
    for (const [wearer, other, reaction, active] of [
        ['Vesna', [], 'direct_stellarswirl', true],
        ['Sucrose', [], 'direct_stellarswirl', true],
        ['Lisa', [], 'direct_stellarconduct', true],
        ['Bennett', ['Lisa'], 'direct_stellarconduct', false],
        ['Bennett', ['Sucrose'], 'direct_stellarswirl', false],
    ]) {
        const source = { ...member(wearer), set: 'HeartOfTheFurnace' }
        const scene = scenario('Sandrone', [source, ...other.map(name => member(name))])
        assert.equal(scene.entry.reaction, reaction)
        assert.equal(simpleArtifactConfig({}, wearer, scene).config_heart_of_the_furnace.rate, Number(active))
        assert.equal(companionEffects(source, scene).effects.some(e => e.id === 'HeartOfTheFurnace4'), active)
    }
})

test('丝柯克零能量普攻在同词条的角斗士和深廊之间优先深廊四件', { skip: !binary }, async t => {
    connectNative(t)
    const scene = scenario('Skirk')
    scene.weapon.name = 'Azurelight'
    const profile = await simpleInput(scene, [], metadata, null, {}, 'Any')
    assert.equal(profile.artifact_config.config_finale_of_the_deep_galleries.rate1, 1)
    assert.equal(simpleArtifactConfig({}, 'Yoimiya', scenario('Yoimiya')).config_finale_of_the_deep_galleries.rate1, 0)
    const galleries = simulatedGear(gear, 'FinaleOfTheDeepGalleries').map(a => ({ ...a, id: a.id + 100 }))
    const stock = [...gear, ...galleries]
    const { results } = await optimizeWithBaseline(profile, stock, gear, { originalIds: gear.map(a => a.id) })
    const ids = ['flower', 'feather', 'sand', 'goblet', 'head'].map(slot => results[0][slot])
    assert.equal(fourPiece(ids.map(id => stock.find(a => a.id === id))), 'FinaleOfTheDeepGalleries')
    // Hold Azurelight's extra bonus off to reproduce the isolated set comparison.
    const isolated = { ...profile, weapon: { ...profile.weapon, params: { Azurelight: { after_skill: true, zero_energy: false } } } }
    assert.equal((await single.targetScore(isolated, gear)).toFixed(2), '6632.35')
    assert.equal((await single.targetScore(isolated, galleries)).toFixed(2), '7932.75')
})

test('同名炉火的队伍加成只生效一次，佩戴者的个人加成不被覆盖', { skip: !binary }, async t => {
    connectNative(t)
    const supports = [member('Vesna'), member('Sucrose')]
    const scene = scenario('Sandrone', supports)
    const ownSet = simulatedGear(gear, 'HeartOfTheFurnace')
    const scores = []
    for (const count of [0, 1, 2]) {
        const team = await Promise.all(supports.map((m, i) => prepareCompanion(
            { ...m, set: i < count ? 'HeartOfTheFurnace' : null }, scene, {})))
        const profile = await simpleInput(scene, team, metadata, null, {}, 'Any')
        scores.push([await single.targetScore(profile, gear), await single.targetScore(profile, ownSet)])
    }
    assert.ok(scores[1][0] > scores[0][0])
    assert.ok(Math.abs(scores[1][1] - scores[0][1]) < 1e-8)
    assert.ok(Math.abs(scores[2][0] - scores[1][0]) < 1e-8)
    assert.ok(Math.abs(scores[2][1] - scores[1][1]) < 1e-8)
})

test('流浪乐章按各档蒸发期望取均值，当前、搜索和候选明细使用同一目标', { skip: !binary }, async t => {
    connectNative(t)
    const { inventory: pieces, cases } = read('../docs/specs/native-rust-kernel/baseline/single.json')
    const base = cases.amber.input
    const owner = member('Neuvillette')
    owner.character = { ...base.character, name: owner.name, params: { Neuvillette: { current_hp: 100 } } }
    owner.weapon = { ...base.weapon, name: 'TheWidsith' }
    const pyro = member('Xiangling')
    const scene = scenario(owner.name, [pyro], owner)
    const team = [await prepareCompanion(pyro, scene, {})]
    const profile = await simpleInput(scene, team, metadata, null, {}, 'Any')
    const current = pieces.slice(0, 5)
    // Independent single-hit results for attack, elemental damage and mastery.
    const expected = (5505.621220418963 + 7538.465978727504 + 7743.678627093339) / 3
    const close = (actual, target) => assert.ok(Math.abs(actual - target) < 1e-6, actual + ' != ' + target)
    close(await single.targetScore(profile, current), expected)
    close((await single.analysis({ ...profile, skill: scene.skill, artifacts: current }, 'None')).vaporize.expectation, expected)
    const { results } = await optimizeWithBaseline(profile, pieces, current, {})
    assert.equal(results.length, 2)
    const builds = results.map(row => ['flower','feather','sand','goblet','head'].map(slot => pieces.find(a => a.id === row[slot])))
    const previews = await single.builds({ ...profile, skill: scene.skill }, builds, 'None')
    for (const [i, artifacts] of builds.entries()) {
        const rolls = await Promise.all([0, 1, 2].map(async index => {
            const params = { TheWidsith: { t1_rate: +(index === 0), t2_rate: +(index === 1), t3_rate: +(index === 2) } }
            const hit = await single.analysis({ ...profile, simpleGenerator: undefined, skill: scene.skill,
                artifacts, weapon: { ...owner.weapon, params } }, 'None')
            return hit.vaporize.expectation
        }))
        close(results[i].value, rolls.reduce((sum, value) => sum + value, 0) / 3)
        close(previews[i].analysis.vaporize.expectation, results[i].value)
    }
})

test('砂糖与目标各持流浪乐章时独立取档，保留绘卷和共鸣，手填精通后只分目标三档', { skip: !binary }, async t => {
    connectNative(t)
    const group = [member('Sucrose'), member('Xiangling'), member('Vodyanitsa')]
    group[0].weapon.name = 'TheWidsith'
    group[2].set = 'ScrollOfTheHeroOfCinderCity'
    const scene = scenario('Neuvillette', group)
    scene.weapon.name = 'TheWidsith'
    const team = await Promise.all(group.map(m => prepareCompanion(m, scene, {})))
    const profile = await simpleInput(scene, team, metadata, null, {}, 'Any')
    const generator = profile.simpleGenerator
    assert.equal(generator.states.length, 9)
    assert.equal(generateDsl(JSON.parse(JSON.stringify(generator))), profile.target_function.dsl_source)
    const mastery = generator.states.map(state => {
        assert.ok(state.buffs.some(b => b.name === 'ResonanceHydro2'))
        assert.ok(state.buffs.some(b => b.name === 'ScrollOfTheHeroOfCinderCity4'))
        return state.buffs.find(b => b.name === 'SucroseTalent2').config.SucroseTalent2.em
    })
    assert.equal(Math.max(...mastery) - Math.min(...mastery), 240)
    const avg = await single.targetScore(profile, gear)
    const fixed = async em => {
        team[0].values.elemental_mastery = em
        const hand = await simpleInput(scene, team, metadata, null, {}, 'Any')
        assert.equal(hand.simpleGenerator.states.length, 3)
        return single.targetScore(hand, gear)
    }
    const ordinary = await fixed(Math.min(...mastery))
    const boosted = await fixed(Math.max(...mastery))
    assert.ok(boosted > ordinary)
    assert.ok(Math.abs(avg - (ordinary * 2 + boosted) / 3) < 1e-6)
})

test('轮换武器逐档计算，后台蝶变不保留前台增益', { skip: !binary }, async t => {
    connectNative(t)
    for (const [name, weapon] of [['Diluc', 'ForgedByTheGoldenMelody'], ['Kaeya', 'BeyondTheChrysalis'],
        ['Amber', 'FadingTwilight'], ['Xingqiu', 'BeyondTheChrysalis']]) {
        const scene = scenario(name)
        scene.weapon.name = weapon
        const profile = await simpleInput(scene, [], metadata, null, {}, 'Any')
        if (name === 'Xingqiu') assert.equal(profile.simpleGenerator, undefined)
        else assert.equal(profile.simpleGenerator.states.length, 3)
        const score = await single.targetScore(profile, gear)
        const preview = await single.analysis({ ...profile, skill: scene.skill, artifacts: gear }, 'None')
        assert.ok(Math.abs(preview.normal.expectation - score) < 1e-6, name)
    }
})

test('原生代表技能与单次期望一致，手填和模拟换套共用面板，搜索遵守套装', { skip: !binary }, async t => {
    connectNative(t)
    const config = {}
    const singer = member('Vodyanitsa')
    const yelan = member('Yelan', 4)
    const withMark = scenario('Ganyu', [singer, yelan])
    const raised = await prepareCompanion(singer, withMark, config)
    const base = await nativeRequest({ operation: 'panel', input: nativeInput({ ...singer,
        artifacts: gear, buffs: [], artifact_config: config }) })
    assert.ok(Math.abs(raised.initial.hp - base.hp - base.base_hp * 0.1) < 1e-6)
    const hand = await prepareCompanion({ ...singer, preset: '', gear: [] }, withMark, config)
    hand.values.hp = raised.initial.hp
    assert.deepEqual(bindCompanion(hand, metadata), bindCompanion(raised, metadata))
    for (const [target, name, c, values, stat, expected] of [
        ['Xingqiu', 'Vodyanitsa', 2, { hp: 50000 }, 'ExtraDmgHydro', 1400],
        ['KamisatoAyaka', 'Shenhe', 0, { atk: 3000 }, 'ExtraDmgCryo', 2465.4],
        ['Ganyu', 'Escoffier', 2, { atk: 2000 }, 'ExtraDmgCryo', 4800],
        ['Ganyu', 'Layla', 4, { hp: 40000 }, 'ExtraDmgChargedAttack', 2000],
        ['HuTao', 'Bennett', 1, { base_atk: 800 }, 'ATKFixed', 966.4],
    ]) {
        const support = member(name, c)
        const plan = scenario(target, [support])
        const effects = companionEffects(support, plan)
        const buffs = bindCompanion({ ...support, ...effects, values }, metadata)
        const panel = await nativeRequest({ operation: 'panel', input: nativeInput({ ...plan,
            artifacts: [], buffs, artifact_config: config }) })
        const contributions = panel.sources.filter(s => s.stat === stat)
        assert.equal(contributions.length, 1, name)
        assert.ok(Math.abs(contributions[0].amount - expected) < 1e-6, name)
    }
    const enemy = { level: 90, ...Object.fromEntries(['pyro','hydro','electro','anemo','geo','cryo','dendro','physical'].map(k=>[k+'_res',.1])) }
    const roster = [
        { ...member('Vodyanitsa'), set: 'ScrollOfTheHeroOfCinderCity', override: 'ScrollOfTheHeroOfCinderCity' },
        member('Xiangling'), member('KaedeharaKazuha'),
    ]
    roster[0].weapon.name = 'ThrillingTalesOfDragonSlayers'
    roster[0].weapon.refine = 5
    roster[2].weapon.name = 'XiphosMoonlight'
    const hydro = scenario('Neuvillette', roster)
    const group = await Promise.all(roster.map(s => prepareCompanion(s, hydro, config)))
    group[2].values.elemental_mastery = 900
    const dragon = await simpleInput(hydro, group, metadata, enemy, config, 'Any')
    const panelFor = (input, buffs = input.buffs) => nativeRequest({ operation: 'panel',
        input: nativeInput({ ...input, artifacts: gear, buffs }) })
    const swords = [member('Bennett'), member('KaedeharaKazuha')]
    for (const source of swords) source.weapon.name = 'XiphosMoonlight'
    const arrow = scenario('Amber', swords)
    const xiphos = await Promise.all(swords.map(s => prepareCompanion(s, arrow, config)))
    for (const source of xiphos) source.values.elemental_mastery = 1000
    const duo = await simpleInput(arrow, xiphos, metadata, enemy, config, 'Any')
    const without = await panelFor(duo, duo.buffs.filter(b => b.name !== 'XiphosMoonlight'))
    assert.ok(Math.abs((await panelFor(duo)).recharge - without.recharge - 0.216) < 1e-6)
    const full = await panelFor(dragon)
    const reduced = await panelFor(dragon, dragon.buffs.filter(b => !['ScrollOfTheHeroOfCinderCity4',
        'XiphosMoonlight', 'ThrillingTalesOfDragonSlayers'].includes(b.name)))
    assert.ok(Math.abs(full.bonus_hydro - reduced.bonus_hydro - 0.12) < 1e-6)
    assert.ok(Math.abs(full.recharge - reduced.recharge - 0.0972) < 1e-6)
    assert.ok(Math.abs(full.atk - reduced.atk - full.base_atk * 0.48) < 1e-6)
    const charged = await single.analysis({ ...dragon, skill: hydro.skill, artifacts: gear }, 'None')
    assert.ok(Math.abs(charged.vaporize.expectation - await single.targetScore(dragon, gear)) < 1e-6)
    const bow = scenario('Amber')
    bow.weapon.name = 'Slingshot'
    const shot = await simpleInput(bow, [], metadata, enemy, config, 'Any')
    const contact = await panelFor(shot)
    assert.ok(contact.sources.some(s => s.stat === 'BonusChargedAttack' && Math.abs(s.amount - 0.36) < 1e-6))
    const team = [member('KaedeharaKazuha'), member('Bennett', 1), member('Yelan')]
    const scene = scenario('HuTao', team)
    const support = await prepareCompanion({ ...team[0], set: 'ViridescentVenerer', override: 'ViridescentVenerer' }, scene, config)
    const manual = await prepareCompanion({ ...team[0], set: 'ViridescentVenerer', preset: '', gear: [] }, scene, config)
    assert.equal(manual.values.elemental_mastery, undefined)
    assert.ok(support.values.elemental_mastery > 0)
    manual.values.elemental_mastery = support.values.elemental_mastery
    assert.deepEqual(bindCompanion(manual, metadata), bindCompanion(support, metadata))
    const donors = [support, await prepareCompanion({ ...team[1], set: 'NoblesseOblige' }, scene, config),
        await prepareCompanion(team[2], scene, config)]
    const goal = await simpleInput(scene, donors, metadata, enemy, config, { Set4: 'GladiatorsFinale' })
    assert.equal(scene.entry.reaction, 'vaporize')
    const baseline = await single.analysis({ ...goal, skill: scene.skill, artifacts: gear }, 'None')
    const before = await single.targetScore(goal, gear)
    assert.ok(Math.abs(before - baseline.vaporize.expectation) < 1e-6)
    const { results } = await optimizeWithBaseline(goal, inventory, gear, {})
    assert.ok(results.length > 0)
    const best = ['flower','feather','sand','goblet','head'].map(slot => inventory.find(a => a.id === results[0][slot]))
    assert.equal(fourPiece(best), 'GladiatorsFinale')
    assert.ok(Math.abs(results[0].value - await single.targetScore(goal, best)) < 1e-6)
    for (const [name, supports] of [
        ['Ganyu', ['Shenhe', 'Vodyanitsa', 'Zhongli']],
        ['Ganyu', ['Escoffier', 'Layla', 'Yelan']],
        ['Xingqiu', ['Yelan', 'Bennett', 'Vodyanitsa']],
        ['Diluc', ['Sucrose', 'Xiangling', 'Xingqiu']],
    ]) {
        const team = supports.map(key => member(key, 6))
        const plan = scenario(name, team)
        const sources = await Promise.all(team.map(m => prepareCompanion(m, plan, config)))
        const profile = await simpleInput(plan, sources, metadata, enemy, config, 'Any')
        const hit = await single.analysis({ ...profile, skill: plan.skill, artifacts: gear }, 'None')
        const score = await single.targetScore(profile, gear)
        assert.ok(score > 0 && Math.abs(score - hit[plan.entry.reaction].expectation) < 1e-6, name)
    }
    for (const name of Object.keys(representativeHits)) {
        const current = scenario(name)
        const profile = await simpleInput(current, [], metadata, enemy, config, 'Any')
        const hit = await single.analysis({ ...profile, skill: current.skill, artifacts: gear }, 'None')
        const score = await single.targetScore(profile, gear)
        assert.ok(score > 0 && Math.abs(score - hit[current.entry.reaction].expectation) < 1e-6, name)
    }
})


test('七组角色均能当目标及队友，强化段按实际元素和突破选择', () => {
    assert.deepEqual(new Set(companions), new Set(Object.keys(characters)))
    assert.deepEqual(new Set(Object.keys(representativeHits)), new Set(companions))
    for (const id of companions) {
        const solo = scenario(id)
        assert.ok(solo.entry.token && !/Heal|Shield/.test(solo.entry.token), id)
    }
    assert.equal(scenario('Eula', [member('RaidenShogun')]).element, 'Physical')
    assert.equal(scenario('Eula', [member('RaidenShogun')]).entry.params.lightfall_stack, 10)
    assert.equal(scenario('Eula', [], member('Eula', 6)).entry.params.lightfall_stack, 20)
    assert.equal(scenario('Varesa').kind, 'plunging')
    assert.equal(scenario('KamisatoAyato').kind, 'normal')
    assert.equal(scenario('Mavuika').kind, 'burst')
    assert.equal(scenario('Skirk', [member('Furina'), member('Escoffier'), member('Xilonen')]).character.params.Skirk.death_crossing_stacks, 2)
    assert.equal(scenario('Nahida', [member('Fischl')]).entry.reaction, 'spread')
    assert.equal(scenario('Nahida').entry.index, 8)
    assert.equal(scenario('Lauma').entry.index, 8)
    assert.equal(scenario('Lauma', [member('Aino')]).entry.reaction, 'direct_moonbloom')
    assert.equal(scenario('Ineffa', [member('Aino')]).entry.reaction, 'direct_moonelectro')
    assert.equal(scenario('Zibai').entry.reaction, 'direct_mooncrystallize')
    assert.equal(scenario('Sandrone', [member('Lisa')]).entry.reaction, 'direct_stellarconduct')
    assert.equal(scenario('Sandrone', [member('Jean')]).entry.reaction, 'direct_stellarswirl')
    assert.equal(scenario('Sandrone').entry.reaction, 'normal')
    const saved = member('Mavuika', 6)
    saved.character.params.Mavuika.c2_def_minus_rate = 1
    assert.equal(scenario('Mavuika', [], saved).character.params.Mavuika.c2_def_minus_rate, 0)
    assert.equal(saved.character.params.Mavuika.c2_def_minus_rate, 1)
})

test('安娜丝塔夏一破后持有一份冰荣勋，四破按来源解锁并区分自身和队友', () => {
    const source = member('Anastasya')
    const self = name => scenario(source.name, [member(name)], source)
    const granted = name => companionEffects(source, scenario(name, [source])).effects.map(e => e.id)
    for (const ascend of [false, true]) {
        Object.assign(source.character, { level: 20, ascend })
        const params = self('Lisa').character.params.Anastasya
        assert.equal(params.cryo_honors, ascend ? 1 : 0)
        assert.equal(params.non_cryo_honors, 0)
        assert.equal(granted('Ganyu').includes('AnastasyaHonors'), ascend)
        source.character.level = 60
        assert.equal(self('Lisa').selfBuffs.some(b => b.name === 'AnastasyaA4'), ascend)
        assert.equal(self('Vesna').selfBuffs.some(b => b.name === 'AnastasyaA4'), false)
        assert.equal(granted('Vesna').includes('AnastasyaA4'), ascend)
        assert.equal(granted('Danica').includes('AnastasyaA4'), ascend)
        assert.equal(granted('Ganyu').includes('AnastasyaA4'), false)
    }
    assert.equal(source.character.params.Anastasya.cryo_honors, 0)
})

test('安娜丝塔夏自身荣勋按命座结算，六层星超导取七层系数，星扩散只乘一次 1.10', { skip: !binary }, async t => {
    connectNative(t)
    const close = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-8, actual + ' vs ' + expected)
    for (const [c, cd, atk] of [[0, 0.12, 0], [1, 0.12, 0.15], [4, 0.156, 0.195]]) {
        const plan = scenario('Anastasya', [], member('Anastasya', c))
        const profile = await simpleInput(plan, [], metadata, null, {}, 'Any')
        const panel = await nativeRequest({ operation: 'panel', input: nativeInput({ ...profile, artifacts: [] }) })
        close(panel.critical_damage, 0.884 + cd)
        close(panel.atk, 541 * (1 + atk))
    }
    for (const [other, reaction, coefficient] of [
        ['Lisa', 'direct_stellarconduct', 1.75], ['Vesna', 'direct_stellarswirl', 1.10],
    ]) {
        const ally = member(other)
        const plan = scenario('Anastasya', [ally])
        const profile = await simpleInput(plan, [await prepareCompanion(ally, plan, {})], metadata, null, {}, 'Any')
        const hit = await single.analysis({ ...profile, skill: plan.skill, artifacts: gear }, 'None')
        close(hit.nativeResults[reaction].detail.coefficient, coefficient)
        close(await single.targetScore(profile, gear), hit[reaction].expectation)
    }
    const source = member('Anastasya')
    const plan = scenario('Vesna', [source])
    const profile = await simpleInput(plan, [await prepareCompanion(source, plan, {})], metadata, null, {}, 'Any')
    const withoutA4 = { ...profile, buffs: profile.buffs.filter(b => b.name !== 'AnastasyaA4') }
    close(await single.targetScore(profile, gear), 1.10 * await single.targetScore(withoutA4, gear))
})

test('按伤害类型、任务等级和来源命座发放增益', () => {
    function grants(target, name, c, others = []) {
        const source = member(name, c)
        return companionEffects(source, scenario(target, [source, ...others.map(id => member(id))])).effects
    }
    const ids = (...args) => grants(...args).map(e => e.id)
    assert.ok(ids('Yoimiya','Yunjin',0).includes('YunjinQ'))
    assert.ok(!ids('HuTao','Yunjin',6).includes('YunjinQ'))
    assert.ok(ids('Xiao','Xianyun',0).includes('XianyunTalent2'))
    assert.ok(!ids('Eula','Shenhe',6).includes('ShenheE'))
    assert.ok(ids('Eula','Shenhe',6).includes('ShenheQ'))
    assert.ok(ids('Cyno','Baizhu',6).includes('BaizhuTalent2'))
    assert.ok(ids('Varka','Venti',6).includes('VentiTalentFreedom'))
    assert.ok(ids('Xiao','Venti',4).includes('VentiTalentFreedom'))
    assert.ok(!ids('Xiao','Venti',3).includes('VentiTalentFreedom'))
    assert.ok(!ids('Xiangling','Venti',4).includes('VentiTalentFreedom'))
    assert.ok(!ids('Sandrone','Venti',4).includes('VentiTalentFreedom'))
    assert.ok(scenario('Venti', [], member('Venti', 4)).selfBuffs.some(b => b.name === 'VentiTalentFreedom'))
    assert.ok(ids('Zibai','Illuga',6).includes('IllugaQ'))
    assert.ok(ids('KamisatoAyaka','YaeMiko',6,['Sandrone']).includes('YaeMikoC2'))
    assert.equal(grants('HuTao','YaeMiko',2).find(e => e.id === 'YaeMikoC2').config.sakura_level, 4)
    assert.ok(!ids('Fischl','YaeMiko',2).includes('YaeMikoC2'))
    assert.ok(ids('Fischl','YaeMiko',1,['Kaeya']).includes('YaeMikoC1'))
    assert.ok(ids('Sandrone','YaeMiko',1).includes('YaeMikoC1'))
    assert.ok(!ids('Fischl','YaeMiko',1).includes('YaeMikoC1'))
    assert.ok(!ids('Fischl','YaeMiko',0,['Kaeya']).includes('YaeMikoC1'))
    assert.ok(!ids('Ganyu','YaeMiko',1).includes('YaeMikoC1'))
    assert.equal(grants('Xiangling','Mona',1).find(e => e.id === 'MonaC1').config.off_field, true)
    assert.equal(grants('HuTao','Mona',1).find(e => e.id === 'MonaC1').config.off_field, false)
    assert.ok(ids('Ineffa','Mona',1).includes('MonaC1'))
    assert.ok(ids('Zibai','Mona',1).includes('MonaC1'))
    assert.ok(!ids('Nefer','Mona',1).includes('MonaC1'))
    assert.ok(!ids('Neuvillette','Mona',1).includes('MonaC1'))
    assert.ok(!ids('Xiangling','Mona',0).includes('MonaC1'))
    for (const level of [69, 70]) {
        const granted = (target, name) => {
            const source = member(name, 4)
            source.character.level = level
            return companionEffects(source, scenario(target, [source])).effects
        }
        assert.equal(granted('Xiao', 'Venti').some(e => e.id === 'VentiTalentFreedom'), level === 70)
        assert.equal(granted('HuTao', 'YaeMiko').some(e => e.id === 'YaeMikoC2'), level === 70)
        assert.equal(granted('Xiangling', 'Mona').find(e => e.id === 'MonaC1').config.off_field, level === 70)
    }
    assert.deepEqual(grants('HuTao','Xilonen',2,['Yelan','Zhongli']).find(e=>e.id==='XilonenC2').config.elements, ['Pyro'])
    assert.equal(grants('Neuvillette','Furina',0)[0].config.fanfare_value, 300)
    assert.equal(grants('Neuvillette','Furina',1)[0].config.fanfare_value, 400)
    assert.equal(grants('KamisatoAyaka','RaidenShogun',0)[0].config.energy, 80)
    const melt = scenario('HuTao', [member('Layla'),member('Shenhe'),member('Zhongli')])
    assert.ok(melt.resonance.some(b=>b.name==='ResonanceCryo2'))
})

test('白术护盾治疗只给受益的前台反应，生命保留小数并在五万封顶', { skip: !binary }, async t => {
    connectNative(t)
    const source = member('Baizhu')
    for (const [target, team] of [['Cyno', []], ['Nefer', [member('Aino')]]]) {
        const plan = scenario(target, [source, ...team])
        const effects = companionEffects(source, plan)
        assert.deepEqual(effects.fields, ['hp'])
        for (const [hp, bloom, spread, moon] of [[49500, 0.99, 0.396, 0.3465], [53000, 1, 0.4, 0.35]]) {
            const buffs = bindCompanion({ ...source, ...effects, values: { hp } }, metadata)
            const panel = await nativeRequest({ operation: 'panel', input: nativeInput({ ...plan, artifacts: [], buffs, artifact_config: {} }) })
            const value = key => panel.sources.filter(s => s.stat === key).reduce((sum, s) => sum + s.amount, 0)
            for (const key of ['EnhanceBurning','EnhanceBloom','EnhanceHyperbloom','EnhanceBurgeon']) {
                assert.ok(Math.abs(value(key) - bloom) < 1e-9, key)
            }
            assert.equal(value('EnhanceAggravate'), spread)
            assert.equal(value('EnhanceSpread'), spread)
            assert.ok(Math.abs(value('EnhanceMoonbloom') - moon) < 1e-9)
            assert.equal(value('EnhanceMoonelectro'), 0)
        }
    }
    for (const target of ['Fischl', 'Ineffa', 'Zhongli']) {
        assert.deepEqual(companionEffects(source, scenario(target, [source])).fields, [])
    }
})

test('常用单击按受益人收集面板，药弹、重击、后台岩伤与月绽放不误吃增益', () => {
    function effects(target, name, others = []) {
        const source = member(name, 6)
        return companionEffects(source, scenario(target, [source, ...others.map(n => member(n))]))
    }
    const has = (target, name, buff) => effects(target, name).effects.some(e => e.id === buff)
    assert.deepEqual(effects('Neuvillette', 'Candace').fields, [])
    assert.deepEqual(effects('Albedo', 'Illuga').fields, [])
    assert.deepEqual(effects('Zhongli', 'Linnea').fields, [])
    assert.deepEqual(effects('Nefer', 'Nilou').fields, [])
    assert.ok(!has('Columbina', 'Linnea', 'LinneaTalent3'))
    assert.ok(!has('Flins', 'Ifa', 'IfaTalent2'))
    assert.ok(!has('Fischl', 'Ifa', 'IfaTalent2'))
    assert.ok(has('Fischl', 'Xiangling', 'XianglingTalent2'))
    assert.ok(!has('Xingqiu', 'Xiangling', 'XianglingTalent2'))
    assert.ok(!has('Neuvillette', 'Xiangling', 'XianglingTalent2'))
    assert.ok(scenario('Xiangling').selfBuffs.some(b => b.name === 'XianglingTalent2'))
    assert.equal(scenario('Ifa').character.params.Ifa.rescue_essentials, 80)
    assert.equal(scenario('Ifa', [], member('Ifa', 2)).character.params.Ifa.rescue_essentials, 160)
    for (const [name, target, buff] of [['Candace','Yoimiya','CandaceTalent2'], ['Xiangling','Diluc','XianglingTalent2'],
        ['Baizhu','Keqing','BaizhuTalent2'], ['Linnea','Zibai','LinneaTalent3'], ['Ifa','Odette','IfaTalent2']]) {
        const source = member(name)
        source.character.level = name === 'Ifa' ? 20 : 60
        for (const ascend of [false, true]) {
            source.character.ascend = ascend
            const result = companionEffects(source, scenario(target, [source]))
            assert.equal(result.effects.some(e => e.id === buff), ascend, name)
        }
    }
})

test('生命、精通和防御按原生面板核对，月结晶与星扩散使用各自的增伤区', { skip: !binary }, async t => {
    connectNative(t)
    const credited = async (target, source, values, others = [], branch) => {
        const plan = scenario(target, [source, ...others.map(n => member(n))])
        if (branch) plan.entry.reaction = branch
        const effects = companionEffects(source, plan)
        const buffs = bindCompanion({ ...source, ...effects, values }, metadata)
        const panel = await nativeRequest({ operation: 'panel', input: nativeInput({ ...plan, artifacts: [], buffs, artifact_config: {} }) })
        return key => panel.sources.filter(s => s.source === source.name && s.stat === key).reduce((sum, s) => sum + s.amount, 0)
    }
    const close = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-8, actual + ' vs ' + expected)
    const candace = await credited('KamisatoAyato', member('Candace', 2), { hp: 30500 })
    close(candace('BonusNormalAndElemental'), 0.3525)
    for (const [hp, expected] of [[29000,0], [30500,0.045], [74445,4]]) {
        const nilou = await credited('Nahida', member('Nilou'), { hp }, [], 'bloom')
        close(nilou('EnhanceBloom'), expected)
    }
    const illuga = member('Illuga')
    illuga.character.skill3 = 9
    const song = await credited('Zibai', illuga, { elemental_mastery: 1000 })
    close(song('ExtraDmgGeo'), 744.8)
    close(song('ExtraDmgDirectMoonCrystallize'), 5026.6)
    illuga.character.level = 60
    const base = await credited('Zibai', illuga, { elemental_mastery: 1000 })
    close(base('ExtraDmgDirectMoonCrystallize'), 4066.6)
    const linnea = await credited('Zibai', member('Linnea', 6), { def: 3400 })
    close(linnea('ElementalMasteryExtra'), 170)
    close(linnea('ElementalMastery'), 0)
    close(linnea('ExtraDmgMoonCrystallize'), 7650)
    close((await credited('Zibai', member('Linnea', 1), { def: 2000 }))('ExtraDmgMoonCrystallize'), 1500)
    close((await credited('Ineffa', member('Ifa'), {}, ['Aino']))('EnhanceMoonelectro'), 0.16)
    close((await credited('Odette', member('Ifa', 2), {}))('StellarSwirlBonus'), 0.384)
    close((await credited('Diluc', member('Xiangling'), {}))('ATKPercentage'), 0.1)
})

test('叶洛亚四破前后均能读取本人及队友预设，人数不变，仅四破后增加爆发定额', { skip: !binary }, async t => {
    connectNative(t)
    const illuga = member('Illuga')
    Object.assign(illuga.character, { level: 60, skill1: 0, skill2: 0, skill3: 0 })
    for (const ascend of [false, true]) {
        illuga.character.ascend = ascend
        const own = scenario('Illuga', [member('Xingqiu')], illuga)
        assert.equal(own.character.params.Illuga.team_hydro_geo_count, 2)
        const self = await simpleInput(own, [], metadata, null, {}, 'Any')
        const zibai = scenario('Zibai', [illuga])
        const source = await prepareCompanion(illuga, zibai, {})
        const teammate = await simpleInput(zibai, [source], metadata, null, {}, 'Any')
        for (const profile of [self, teammate]) {
            const panel = await nativeRequest({ operation: 'panel', input: nativeInput({ ...profile, artifacts: gear }) })
            const em = profile === self ? panel.elemental_mastery : source.values.elemental_mastery
            assert.ok(em > 0)
            const amount = stat => panel.sources.filter(s => s.stat === stat).reduce((sum, s) => sum + s.amount, 0)
            assert.ok(Math.abs(amount('ExtraDmgGeo') / em - (ascend ? 0.476 : 0.336)) < 1e-8)
            assert.ok(Math.abs(amount('ExtraDmgDirectMoonCrystallize') / em - (ascend ? 3.2192 : 2.2592)) < 1e-8)
            assert.ok(await single.targetScore(profile, gear) > 0)
        }
    }
})

test('莉奈娅重锤按技能层数取一次定额，叶洛亚本人能吃爆发，单次和配装同值', { skip: !binary }, async t => {
    connectNative(t)
    for (const [name, c] of [['Linnea', 1], ['Linnea', 6], ['Illuga', 0]]) {
        const plan = scenario(name, [], member(name, c))
        const profile = await simpleInput(plan, [], metadata, null, {}, 'Any')
        const panel = await nativeRequest({ operation: 'panel', input: nativeInput({ ...profile, artifacts: gear }) })
        if (name === 'Linnea') {
            assert.equal(plan.entry.params.c1_record_mega_layers, 5)
            assert.equal(plan.entry.params.c1_record_mooncrystallize_rate, 0)
            assert.ok(Math.abs(panel.elemental_mastery_extra - panel.def * 0.05) < 1e-6)
        } else {
            assert.equal(plan.character.params.Illuga.team_hydro_geo_count, 1)
            assert.ok(panel.sources.some(s => s.stat === 'ExtraDmgGeo' && s.amount > 0))
        }
        const hit = await single.analysis({ ...profile, skill: plan.skill, artifacts: gear }, 'None')
        const score = await single.targetScore(profile, gear)
        assert.ok(score > 0 && Math.abs(score - hit[plan.entry.reaction].expectation) < 1e-6, name)
        if (name === 'Linnea') {
            const skill = { ...plan.skill, config: { Linnea: { ...plan.entry.params, c1_record_mega_layers: 0 } } }
            const without = await single.analysis({ ...profile, skill, artifacts: gear }, 'None')
            assert.ok(score > without.direct_mooncrystallize.expectation)
        }
    }
})

test('默认解锁课业与谕示的增益进入原生单次与配装，八重本人和来源面板只加一次精通', { skip: !binary }, async t => {
    connectNative(t)
    const check = async (target, team, stat, expected) => {
        const scene = scenario(target.name, team, target)
        const members = await Promise.all(team.map(m => prepareCompanion(m, scene, {})))
        const profile = await simpleInput(scene, members, metadata, null, {}, 'Any')
        const panel = await nativeRequest({ operation: 'panel', input: nativeInput({ ...profile, artifacts: [] }) })
        const amounts = panel.sources.filter(s => s.stat === stat).map(s => s.amount).filter(Boolean)
        assert.deepEqual(amounts, [expected], target.name + ' ' + stat)
        const hit = await single.analysis({ ...profile, skill: scene.skill, artifacts: gear }, 'None')
        const score = await single.targetScore(profile, gear)
        assert.ok(score > 0 && Math.abs(score - hit[scene.entry.reaction].expectation) < 1e-6, target.name)
    }
    await check(member('Xiao'), [member('Venti', 4)], 'AnemoBonus', 0.25)
    await check(member('Venti', 4), [], 'AnemoBonus', 0.25)
    await check(member('HuTao'), [member('Mona', 1)], 'EnhanceVaporize', 0.15)
    await check(member('Xiangling'), [member('Mona', 1)], 'EnhanceVaporize', 0.24)
    await check(member('Mona', 1), [member('Amber')], 'EnhanceVaporize', 0.15)
    await check(member('Fischl'), [member('YaeMiko', 1), member('Kaeya')], 'ElectroBonus', 0.5)
    await check(member('Xiao'), [member('YaeMiko', 2)], 'ElementalMastery', 200)
    await check(member('YaeMiko', 2), [], 'ElementalMastery', 200)
    await check(member('YaeMiko', 2), [member('Sandrone')], 'ElementalMastery', 200)
    const donor = async c => {
        const yae = member('YaeMiko', c)
        const scene = scenario('Keqing', [yae, member('Nahida')])
        return (await prepareCompanion(yae, scene, {})).initial.elemental_mastery
    }
    assert.equal(await donor(2) - await donor(1), 200)
})

test('珐露珊基础攻击与岩峰巡歌防御保留来源面板小数', { skip: !binary }, async t => {
    connectNative(t)
    async function grant(target, member, field, stat, expected) {
        const scene = scenario(target, [member])
        const source = await prepareCompanion(member, scene, {})
        const value = source.initial[field]
        assert.ok(value > 0 && !Number.isInteger(value), field)
        const profile = await simpleInput(scene, [source], metadata, null, {}, 'Any')
        const panel = await nativeRequest({ operation: 'panel', input: nativeInput({ ...profile, artifacts: gear }) })
        const amount = panel.sources.filter(s => s.source === member.name && s.stat === stat)
            .reduce((sum, s) => sum + s.amount, 0)
        assert.ok(Math.abs(amount - expected(value)) < 1e-8, stat + ' ' + amount)
        assert.ok(await single.targetScore(profile, gear) > 0)
    }
    const faruzan = member('Faruzan')
    faruzan.character.level = 81
    faruzan.weapon.name = 'FavoniusWarbow'
    await grant('Xiao', faruzan, 'base_atk', 'ExtraDmgAnemo', () => 638.3 * 0.32)
    const xilonen = member('Xilonen')
    xilonen.weapon.name = 'PeakPatrolSong'
    xilonen.gear = structuredClone(gear)
    xilonen.gear[0].sub_stats[0] = ['DEFPercentage', 0.073]
    await grant('Neuvillette', xilonen, 'def', 'HydroBonus', def => Math.min(3200, def) * 0.00008)
})

test('队友面板按来源元素结算荣勋，砂糖固定精通只分给目标扩散元素', { skip: !binary }, async t => {
    connectNative(t)
    const shenhe = member('Shenhe')
    const attack = async c => (await prepareCompanion(shenhe,
        scenario('Ganyu', [shenhe, member('Anastasya', c)]), {})).initial.atk
    assert.ok(Math.abs(await attack(1) - await attack(0) - 489 * 0.15) < 1e-6)

    const fischl = member('Fischl')
    const mastery = async (target, support) => (await prepareCompanion(fischl,
        scenario(target, [fischl, support, member('Nahida')]), {})).initial.elemental_mastery
    const base = await mastery('Keqing', member('Jean'))
    assert.equal(await mastery('Keqing', member('Sucrose')), base + 50)
    assert.equal(await mastery('HuTao', member('Sucrose')), base)
    assert.equal(await mastery('Keqing', member('Anastasya', 1)), base + 60)
})

test('纺月精通按全队月兆结算到万叶并去重，手填面板不再叠加', { skip: !binary }, async t => {
    connectNative(t)
    const kazuha = member('KaedeharaKazuha')
    const wearer = name => ({ ...member(name), set: 'SpinMoonSerenade', override: 'SpinMoonSerenade' })
    for (const [supports, amount] of [
        [[wearer('Xingqiu')], 0],
        [[wearer('Aino')], 60],
        [[wearer('Aino'), wearer('Jahoda')], 120],
    ]) {
        const group = [kazuha, ...supports]
        const scene = scenario('Furina', group)
        const team = await Promise.all(group.map(m => prepareCompanion(m, scene, {})))
        assert.equal(team[0].initial.elemental_mastery, 153 + amount)
        const panel = async () => {
            const profile = await simpleInput(scene, team, metadata, null, {}, 'Any')
            return nativeRequest({ operation: 'panel', input: nativeInput({ ...profile, artifacts: gear }) })
        }
        const before = await panel()
        team[0].values.elemental_mastery = 800
        const after = await panel()
        const hydro = p => p.sources.filter(s => s.source === 'KaedeharaKazuha' && s.stat === 'HydroBonus')
            .reduce((sum, s) => sum + s.amount, 0)
        assert.ok(Math.abs(hydro(before) - (153 + amount) * 0.0004) < 1e-8)
        assert.ok(Math.abs(hydro(after) - 0.32) < 1e-8)
    }
})

test('来源面板吃队友固定增益，纳西妲只转化可用精通并逐候选比较', { skip: !binary }, async t => {
    connectNative(t)
    const donor = member('Shenhe')
    const team = [donor, { ...member('Zhongli'), set: 'TenacityOfTheMillelith' },
        { ...member('Layla'), set: 'NoblesseOblige' }]
    const boosted = await prepareCompanion(donor, scenario('Ganyu', team), {})
    const plain = await prepareCompanion(donor, scenario('Ganyu', [donor]), {})
    const panel = profile => nativeRequest({ operation: 'panel', input: nativeInput({ ...profile, artifacts: gear }) })
    const source = await panel({ ...donor, buffs: [], artifact_config: {} })
    assert.ok(Math.abs(boosted.initial.atk - plain.initial.atk - 0.4 * source.base_atk) < 1e-6)
    const sigewinne = member('Sigewinne')
    const feather = companionEffects(sigewinne, scenario('Fischl', [sigewinne]))
    assert.equal(bindCompanion({ ...sigewinne, ...feather, values: { hp: 50000 } }, metadata)[0].config.BaseDmg.value, 1600)
    assert.deepEqual(companionEffects(sigewinne, scenario('Yelan', [sigewinne])).fields, [])
    const group = [member('Nahida'), member('Kaeya')]
    const scene = scenario('Keqing', group)
    const members = await Promise.all(group.map(m => prepareCompanion(m, scene, {})))
    members[0].values.elemental_mastery = 400
    members[1].values.elemental_mastery = 800
    const profile = await simpleInput(scene, members, metadata, null, {}, 'Any')
    const base = await panel(profile)
    assert.equal(base.elemental_mastery_extra, 200)
    const candidate = async em => panel({ ...profile, buffs: [...profile.buffs,
        { name: 'ElementalMastery', config: { ElementalMastery: { value: em - base.elemental_mastery_convertible } } }] })
    assert.equal((await candidate(960)).elemental_mastery_extra, 240)
    assert.equal((await candidate(1200)).elemental_mastery_extra, 250)
    const shared = await panel({ ...profile, buffs: [...profile.buffs,
        { name: 'ElementalMastery', config: { ElementalMastery: { value: 900 - base.elemental_mastery_convertible } } },
        { name: 'SucroseTalent2', config: { SucroseTalent2: { em: 1000 } } }] })
    assert.equal(shared.elemental_mastery_convertible, 900)
    assert.equal(shared.elemental_mastery_extra, 425)
    const fixed = await panel({ ...profile, buffs: [{ name: 'NahidaTalent1', config: { NahidaTalent1: { max_em: 0 } } }] })
    assert.equal(fixed.elemental_mastery_extra, 0)
})
