// Share the CPU timing fixtures and the per-contact GPU comparison. Rebuild
// every chosen set on the same plan and return to the original equipment.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { reference, setRows } from '../native-baseline/equipment-axis.mjs'
import { weapon } from '../interface-audit-7108.mjs'
import { auditBatch, experiment } from './compare.mjs'

const [cpu, gpu, id] = process.argv.slice(2)
assert.ok(cpu && gpu && id, 'Usage: node equipment.mjs <cpu> <gpu> <adapter>')

function check(axis, role, arm) {
    const {team} = experiment(axis, 1)
    if (arm) team.profiles[role].weapon = weapon(arm)
    const rows = arm ? [{ label: arm, gear: team.profiles.map(p => p.artifacts) }] : setRows(team, axis)
    const inventory = [...new Map(rows.flatMap(row => row.gear.flat().map(item => [item.id, item]))).values()]
    const candidates = rows.map(row => row.gear.map(items => items.map(a => a.id)))
    const legacy = reference(team)
    const request = { operation: 'joint_batch', team, inventory, candidates }
    let maxLegacyAbs = 0
    const stats = auditBatch(cpu, gpu, Number(id), arm ?? axis, request, {
        sampleCount: rows.length,
        inspect(ordinary, accelerated, details) {
            if (!arm) {
                assert.deepEqual(ordinary.at(-1), ordinary[0])
                assert.deepEqual(accelerated.at(-1), accelerated[0])
            }
            for (const [index, {gear, label}] of rows.entries()) {
                if (label === '2/OceanHuedClam') {
                    // The first bubble was previously appended as hit #82.
                    // Its contact belongs at index 23 and precedes later hits.
                    const hit = details[index].paths[0].report.hits[23]
                    assert.equal(hit.action, 'OceanHuedClam')
                    assert.equal(hit.at.time, 8500 * 3)
                    assert.equal(hit.role, 2)
                    const report = JSON.parse(execFileSync(gpu, ['execute', id], {
                        encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
                        input: JSON.stringify({ ...request, candidates: [candidates[index]], detail: true, verify: true }),
                    }))
                    assert.equal(report.verified, 1)
                    assert.deepEqual(report.rows[0], details[index])
                }
                const old = legacy.evaluate(gear)
                for (const [actor, {expectation}] of old.character_damage.entries()) {
                    const delta = Math.abs(accelerated[index].contributions[actor] - expectation)
                    assert.ok(delta <= 1e-8 * Math.max(1, Math.abs(expectation)), [axis, label, actor, delta].join(' '))
                    maxLegacyAbs = Math.max(maxLegacyAbs, delta)
                }
            }
        },
    })
    assert.equal(stats.changed, 0, axis)
    console.log(JSON.stringify({...stats, maxLegacyAbs}))
}

for (const axis of ['lunar', 'freeze-song', 'stellar-swirl', 'stellar-beacon']) check(axis)
for (const [axis, role, arm] of [
    ['freeze-song', 0, 'PrimordialJadeCutter'], ['freeze-song', 1, 'TheBlackSword'],
    ['freeze-song', 2, 'RoyalSpear'], ['freeze-song', 3, 'TheWidsith'],
    ['stellar-hunter', 0, 'PrototypeArchaic'], ['lunar', 2, 'Messenger'],
]) check(axis, role, arm)
