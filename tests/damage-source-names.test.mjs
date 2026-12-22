import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import buffs from '../src/assets/_gen_buff.js'
import { damageSourceName } from '../src/algorithms/damage-source-names.mjs'

const zh = JSON.parse(readFileSync(new URL('../src/i18n/generated/zh-cn.json', import.meta.url)))
const label = (key, entries = []) => damageSourceName(key, index => zh[index], entries)

test('stellar damage identifies Sandrone passives and constellation', () => {
    assert.equal(label('Sandrone.em_conversion_active'), '桑多涅·淑女的行事准则生效')
    assert.equal(label('Sandrone.C1'), '桑多涅·一命')
    assert.equal(label('Sandrone.stellar_base_active'), '桑多涅·星耀祝礼·唯理为光生效')
})

test('native character contribution keys and registered buffs have display names', () => {
    const directory = new URL('../kuutar_core/src/branches/', import.meta.url)
    const keys = new Set(['Traveler.resonance'])
    for (const file of readdirSync(directory).filter(name => name.endsWith('.rs'))) {
        const code = readFileSync(new URL(file, directory), 'utf8')
        for (const [, key] of code.matchAll(/\.add\(\s*"([A-Z]\w*\.\w+)"/g)) keys.add(key)
    }
    for (const key of [...keys, ...Object.keys(buffs)]) assert.match(label(key), /\p{Script=Han}/u, key)
    assert.equal(label('CryoTraveler.C2'), '旅行者·冰·二命')
    assert.equal(label('Unknown.effect'), 'Unknown.effect')
})

test('linked buffs resolve by their native identity without exposing preset IDs', () => {
    const id = 'preset:synthetic'
    const entries = [
        { source_id: id, source_character: 'Sandrone', name: 'SandroneTalent1' },
        { source_id: id, source_character: 'Sandrone', source_effect: id + ':SandroneC1', name: 'SandroneC1' },
    ]
    assert.equal(label(id, entries), label('SandroneTalent1'))
    assert.equal(label(id + ':SandroneC1', entries), label('SandroneC1'))
    entries.push({ source_id: id, source_character: 'Sandrone', name: 'SandroneC1' })
    assert.equal(label(id, entries), '桑多涅')
})
