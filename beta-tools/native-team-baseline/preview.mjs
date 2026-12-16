// Cross-check only. The native page has no dependency on this script or
// the legacy multiplier preview. No player inventory or settings are used.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { api } from '../runtime.mjs'
import { createSkillMultiplierPreview } from '../../beta-data/team-engine/multiplier-preview.mjs'
import { previewRequest } from '../../src/pages/TeamOptimizationPage/native-preview.mjs'

const binary = process.env.KUUTAR_NATIVE_BIN
assert.ok(binary, 'set KUUTAR_NATIVE_BIN to the local native CLI executable')
const read = name => JSON.parse(readFileSync(new URL(
    '../../docs/specs/native-rust-kernel/baseline/team-' + name + '.json', import.meta.url,
)))
const cases = ['lunar', 'freeze-omen', 'freeze-song', 'stellar-beacon', 'stellar-cryo',
    'stellar-hunter', 'stellar-sakura', 'stellar-swirl', 'stellar-vortex']
const differences = []
let rotations = 0, casts = 0

for (const name of cases) {
    const { axis, characters } = read(name + '-input').team.rotation
    const rosters = [characters]
    if (name !== 'lunar') rosters.push(read(name + '-scores')['6'].characters)
    for (const [high, party] of rosters.entries()) {
        const key = name + (high ? '/high' : '/default')
        const old = createSkillMultiplierPreview(api, axis, party)
        const request = previewRequest({ ...axis, selections: [] }, party)
        const child = spawnSync(binary, [], {
            input: JSON.stringify(request), encoding:'utf8', maxBuffer:16 * 1024 * 1024,
        })
        if (child.error) throw child.error
        assert.equal(child.status, 0, child.stderr + child.stdout.slice(0, 300))
        const actual = JSON.parse(child.stdout)
        assert.equal(actual.duration, old.duration, key)
        assert.equal(actual.endHit, old.endHit, key)
        assert.equal(actual.casts.length, old.casts.length, key)
        for (const cast of old.casts) {
            const found = actual.casts.find(row => row.id === cast.id)
            assert.deepEqual(found, cast, key + '/' + cast.id)
            casts++
        }
        for (const [role, member] of actual.roles.entries()) {
            const expected = old.roles[role]
            assert.equal(member.character.name, expected.character.name)
            const where = key + '/' + member.character.name
            for (const group of ['base', 'effective']) {
                for (const stat of ['atk', 'hp', 'def', 'em']) {
                    const a = member[group][stat], b = expected[group][stat]
                    assert.ok(Math.abs(a-b) < 1e-8, where + '/' + group + '/' + stat + ' ' + a + ' vs ' + b)
                }
            }
            if (member.hits.length !== expected.hits.length) {
                differences.push([where, member.hits.length, expected.hits.length])
            }
        }
        rotations++
    }
}

// A legacy ordinary hydro swirl could remove water. With no manual selection,
// the projected zero-coefficient reaction rows reflect the untouched gauge.
assert.deepEqual(differences, [
    ['stellar-swirl/high/Vesna', 62, 59],
    ['stellar-swirl/high/Faruzan', 15, 16],
    ['stellar-vortex/default/Vesna', 56, 57],
])
console.log({ rotations, casts, differences })
