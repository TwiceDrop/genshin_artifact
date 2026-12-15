// All input comes from the public metadata and synthetic import rows.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { api } from './runtime.mjs'
import { chars, weapons, sets, targets, fixture } from './interface-audit-7108.mjs'
import { BREAKS, createMysConverter } from '../src/import/miyoushe.mjs'
import { prepareAscensionInference } from '../src/native/ascension.mjs'
import { readFileSync } from 'node:fs'

const exe = process.argv[2]
assert(exe, 'node beta-tools/native-ascension.mjs <kuutar_core executable>')
const locale = JSON.parse(readFileSync('src/i18n/generated/zh-cn.json'))
let calls = 0
let table
process.env.VUE_APP_KUUTAR_NATIVE = '1'
const inferAscend = await prepareAscensionInference(() => assert.fail('legacy kernel loaded'), async request => {
    calls++
    assert.deepEqual(request, {operation: 'ascension_hp'})
    table = JSON.parse(execFileSync(exe, [], { input: JSON.stringify(request), encoding: 'utf8' }))
    return table
})
assert.deepEqual(Object.keys(table).sort(), Object.keys(chars).sort())
const converter = createMysConverter({ characters: chars, weapons, artifacts: sets, targets, locale, inferAscend })
let count = 0
for (const name of Object.keys(chars)) {
    const { character, weapon } = fixture(name)
    for (const level of BREAKS) {
        for (const ascend of [false, true]) {
            const c = { ...character, level, ascend }
            const hp = api.CommonInterface.get_attribute({ character: c, weapon, artifacts: [], buffs: [], artifact_config: null }).hp['角色基础生命']
            assert.equal(table[name][level][Number(ascend)], hp, name + ' ' + level + ' ' + ascend)
            for (const delta of [-3, 0, 3]) assert.equal(inferAscend(c, weapon, hp + delta), ascend)
            for (const delta of [-4, 4]) assert.equal(inferAscend(c, weapon, hp + delta), undefined)
            count++
        }
    }
}

const example = {base: { id: 99901001, name: locale[chars.Illuga.nameLocale], element: 'Rock', level: 80, actived_constellation_num: 0 },
    weapon: { name: locale[weapons.BeginnersProtector.nameLocale], level: 90, promote_level: 6, affix_level: 1 },
    skills: [1,2,3].map(i => ({ skill_type: 1, name: locale[chars.Illuga['skillName' + i]], level: 1 })),
    selected_properties: [{ property_type: 2000, base: '11134' }], relics: [] }
const before = structuredClone(example)
const character = row => converter.character(row, '100000001').preset.character
assert.equal(character(example).ascend, true)
assert.deepEqual(example, before)
assert.equal(character({ ...example, promote_level: 5 }).ascend, false)
assert.throws(() => character({ ...example, selected_properties: [] }), /缺少可靠基础生命/)
assert.equal(calls, 1)
console.log(JSON.stringify({ characters: Object.keys(chars).length, levels: BREAKS, values: count, calls }))
