import assert from 'node:assert/strict'
import catalog from '../../beta-data/roster-attributes.mjs'
import { rosterAttributes, weaponBaseStats } from '../../src/algorithms/roster-attributes.mjs'
import { comparePanelRolls, uniqueArtifactSubstatValue } from '../../src/algorithms/roster-panel-rolls.mjs'
import { tiersByStar } from '../../src/algorithms/artifact-roll-tiers.mjs'
import { createNativeRoster } from '../../src/native/roster.mjs'
import { nativeBatch } from '../native-stream.mjs'
import { syntheticGear } from '../native-transport/gear.mjs'

// Same four starting lines and five upgrades as syntheticGear, using the
// lowest tiers and rounding each total to its in-game display precision.
function lowTierGear() {
    return syntheticGear().map(item => ({
        ...item, sub_stats: [['CriticalRate',.082],['CriticalDamage',.109],['ElementalMastery',33],['Recharge',.091]],
    }))
}

const exe = process.argv[2]
assert(exe, 'node beta-tools/native-roster/compare.mjs <kuutar_core executable>')
const queue = []
const native = createNativeRoster(request => new Promise((resolve, reject) => queue.push({request, resolve, reject})))
const pending = []
const baseline = { character: {name: 'Kaeya', level: 90, ascend: false, constellation: 0},
    weapon: {name: 'DullBlade', level: 70, ascend: false, refine: 1}, artifacts: [] }
const stats = { panels: 0, weapons: 0, comparisons: 0, exports: 0 }
async function panel(gear, sources) {
    const expected = rosterAttributes(gear, sources ? (i,j) => sources[i][j] : undefined)
    const actual = await native.nativeRoster(gear, {sources})
    const label = gear.character.name + ' ' + gear.weapon.name
    assert.deepEqual(actual, expected, label)
    assert.deepEqual(Object.keys(actual), Object.keys(expected), label)
    for (const key of Object.keys(actual)) assert.deepEqual(Object.keys(actual[key]), Object.keys(expected[key]), label+' '+key)
    stats.panels++
}
async function compare(gear, targets) {
    const expected = comparePanelRolls(gear, targets)
    assert.deepEqual(await native.nativeCompareRolls(gear, targets), expected)
    stats.comparisons++
}
async function exportPanel(gear) {
    const expected = rosterAttributes({ ...gear, artifacts: gear.artifacts.map(item => ({
        ...item, sub_stats: item.sub_stats.map(([key,n]) => [key, uniqueArtifactSubstatValue(item.star, item.level, key, n)]),
    })) })
    assert.deepEqual(await native.nativeExportPanel(gear), expected)
    stats.exports++
}

for (const name of Object.keys(catalog.characters)) {
    for (const level of [1,20,40,50,60,70,80,90,100]) {
        for (const ascend of [20,40,50,60,70,80].includes(level) ? [false,true] : [false]) {
            const character = { name, level, ascend, constellation: ascend || level >= 90 ? 6 : 0 }
            pending.push(panel({ ...baseline, character }))
        }
    }
}
for (const name of Object.keys(catalog.weapons)) {
    const batch = [1,2,19,20,35,40,50,60,70,80,90].flatMap(level => [false,true].map(ascend => ({name, level, ascend})))
    pending.push(native.nativeWeaponStats(batch).then(answer => {
        assert.deepEqual(answer, batch.map(weaponBaseStats), name)
        stats.weapons += batch.length
    }))
    for (let refine = 1; refine <= 5; refine++) {
        pending.push(panel({...baseline, weapon: {name, level: 90, ascend: false, refine}}))
    }
}
for (const name of Object.keys(catalog.sets)) {
    const items = syntheticGear().map(item => ({...item, set_name:name}))
    const labels = items.map((a,i) => [a.main_stat,...a.sub_stats].map((_,j) => '来源 ' + i + '/' + j))
    for (let n=1; n<=5; n++) pending.push(panel({ ...baseline, artifacts: items.slice(0,n) }, labels.slice(0,n)))
}

const targets = { hp: '20000', atk: '1739', def: '', elemental_mastery: null, recharge: '125.4', critical: '50.8', critical_damage: '139.8' }
for (const make of [syntheticGear, lowTierGear]) {
    const gear = { ...baseline, artifacts: make() }
    pending.push(compare(gear, targets), exportPanel(gear))
    pending.push(compare(gear, Object.fromEntries(Object.keys(targets).map(k => [k, '']))))
}
for (const [star, lines] of Object.entries(tiersByStar)) {
    for (const [key, tiers] of Object.entries(lines)) {
        for (const amount of tiers) {
            const flat = key.endsWith('Fixed') || key === 'ElementalMastery'
            const n = Math.round(amount * (flat ? 1 : 1000)) / (flat ? 1 : 1000)
            const item = {star:+star,level:0,set_name:'GladiatorsFinale',main_stat:['CryoBonus',.07],sub_stats:[[key,n]]}
            pending.push(exportPanel({...baseline,artifacts:[item]}))
            if (+star >= 2 && +star <= 3) pending.push(compare({...baseline, artifacts:[item]}, targets))
        }
    }
}

const responses = nativeBatch(exe, queue.map(row => row.request))
for (const [i, row] of responses.entries()) {
    if (row.error) queue[i].reject(Error(JSON.stringify({index:i, reason:row.error, query:queue[i].request.query})))
    else queue[i].resolve(row)
}
await Promise.all(pending)
console.log(JSON.stringify({ requests: queue.length, ...stats }))
