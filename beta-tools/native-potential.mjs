// Synthetic probes through the actual composed public API. No saved builds.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { api, read } from './runtime.mjs'
import { config, fixture, gear, optimizer, targets } from './interface-audit-7108.mjs'

const exe = process.argv[2]
assert(exe, 'node beta-tools/native-potential.mjs <kuutar_core executable>')
function native(requests) {
    const child = spawnSync(exe, ['--json-lines'], {
        input: requests.map(x => JSON.stringify(x)).join('\n') + '\n', encoding: 'utf8', maxBuffer: 16 << 20
    })
    if (child.error) throw child.error
    assert.equal(child.status, 0, child.stderr)
    const rows = child.stdout.trim().split(/\r?\n/).map(line => JSON.parse(line))
    assert.equal(rows.length, requests.length)
    return rows
}

const stats = {
    ATKFixed: 19, ATKPercentage: .058, HPFixed: 299, HPPercentage: .058, DEFFixed: 23,
    DEFPercentage: .073, Recharge: .065, ElementalMastery: 23, CriticalRate: .039,
    CriticalDamage: .078, HealingBonus: .045, HydroBonus: .058, AnemoBonus: .058,
    CryoBonus: .058, ElectroBonus: .058, PyroBonus: .058, GeoBonus: .058,
    DendroBonus: .058, PhysicalBonus: .0725
}
const probes = Object.entries(stats).map((main_stat, i) => ({ ...gear[0], id: i + 10, main_stat, sub_stats: [] }))

function compare(expected, actual, key) {
    assert(!actual.error, key + ' ' + JSON.stringify(actual.error))
    assert.equal(expected.length, actual.length)
    let maxAbs = 0
    for (const [i, [id, value]] of expected.entries()) {
        assert.equal(actual[i][0], id, key + ' rank at index ' + i)
        maxAbs = Math.max(maxAbs, Math.abs(actual[i][1] - value))
    }
    assert(maxAbs < 1e-10, key + ' absolute difference ' + maxAbs)
    return maxAbs
}

function potential() {
    const {name, config: options} = read('src/assets/_gen_pf.js').ArtifactEff
    const pf = { name, config: config(name, options) }
    const varied = structuredClone(pf)
    for (const [i, row] of options.entries()) {
        varied.config.ArtifactEff[row.name] = row.type === 'bool' ? true : (i + 1) / 20
    }
    const base = [['ATKFixed', 19], ['CriticalRate', .039], ['ATKPercentage', .058], ['HPPercentage', .058]]
    const inventory = [...gear]
    for (const [star, max] of [[3, 12], [4, 16], [5, 20]]) {
        for (const level of [0, max - 5, max - 4, max - 1, max]) {
            const id = 10 + inventory.length
            const set_name = id % 2 ? 'EpochalAdvent' : 'EmpyreanSojourn'
            inventory.push({ ...gear[0], id, star, level, set_name, sub_stats: base.slice(0, level < max - 4 ? 3 : 4) })
        }
    }
    inventory.push({ ...gear[0], id: 50, level: 12, sub_stats: base.slice(0, 2) })
    const requests = [pf, varied, {name, config: 'NoConfig'}].map(pf => ({ operation: 'potential', inventory, pf }))
    const rust = native(requests)
    return { artifacts: inventory.length, profiles: requests.length, maxAbs: Math.max(...requests.map(({pf}, i) =>
        compare(api.PotentialInterface.get_potential(inventory, pf), rust[i], 'potential ' + i))) }
}

function ranking() {
    const inventory = [...probes, ...gear]
    const requests = Object.entries(targets).map(([name, target]) => {
        const { character, weapon, target_function: goal } = fixture(target.for === 'common' ? 'Kaeya' : target.for, name)
        return { operation: 'artifact_rank', input: { character, weapon, artifacts: [], buffs: [] }, goal, inventory }
    })
    for (const [melt_rate, vaporize_rate] of [[.2,0],[.5,.5],[.75,.1],[1,1]]) {
        const test = structuredClone(requests.find(r => r.goal.name === 'GamingDefault'))
        test.goal.params.GamingDefault = { melt_rate, vaporize_rate }
        requests.push(test)
    }
    const rust = native(requests)
    const supported = new Set()
    let rejected = 0, maxAbs = 0
    for (const [i, {input, goal}] of requests.entries()) {
        let old
        // Unimplemented targets emit a WASM panic trace before the public
        // wrapper reports a typed error. Preserve every other diagnostic.
        const log = console.error
        console.error = (...args) => {
            if (!/panicked at .*target_functions[\s\S]*not implemented/.test(String(args[0]))) log(...args)
        }
        try {
            old = api.CommonInterface.get_artifacts_rank_by_character(input.character, input.weapon, goal, inventory)
        } catch (error) {
            assert.match(error.message, /静态评分|单人配装/)
            assert.equal(rust[i].error?.field, 'artifact_rank.goal', goal.name)
            rejected++
            continue
        } finally {
            console.error = log
        }
        supported.add(goal.name)
        maxAbs = Math.max(maxAbs, compare(old, rust[i], goal.name))
    }
    assert.equal(supported.size, 15)
    assert.equal(rejected + supported.size, Object.keys(targets).length)
    return { supported: supported.size, rejected, artifacts: inventory.length, maxAbs }
}

function theoretical() {
    // Legacy draws a new random population on every call. Compare the entire
    // output domain and report the measured means separately. Analytic ATK
    // expectations are verified independently in tests/potential.rs.
    const observations = {}
    for (const name of ['MaxATK','MaxHP','MaxDEF','MaxEM','MaxRecharge']) {
        const x = optimizer(fixture('Kaeya', name))
        const { character, weapon, target_function: goal, enemy, buffs, artifact_config } = x
        const input = { character, weapon, enemy, buffs, artifact_config, artifacts: [] }
        const request = { operation: 'theoretical_set', input, goal, seed: 321 }
        const [rust, repeated] = native([request, request])
        const old = api.CalcArtifactBestSet.calc_artifact_best_set(x)
        const domain = rows => rows.map(({set_type,stats}) => JSON.stringify([set_type,stats])).sort()
        assert.equal(rust.complete, true, JSON.stringify(rust.error))
        assert.deepEqual(rust, repeated)
        assert.deepEqual(domain(rust.results), domain(old), name)
        for (const rows of [old, rust.results]) {
            assert(rows.every(({value}, i) => Number.isFinite(value) && (!i || rows[i-1].value <= value)))
        }
        const mean = rows => rows.length ? rows.reduce((s, row) => s + row.value, 0) / rows.length : null
        observations[name] = { count: old.length, observed: mean(old), seeded: mean(rust.results) }
        if (name === 'MaxATK') {
            const constant = { ...goal, use_dsl: true, dsl_source: 'result = 1' }
            const oldConstant = api.CalcArtifactBestSet.calc_artifact_best_set({ ...x, target_function: constant })
            const [actual] = native([{...request, goal: constant}])
            assert.equal(oldConstant.length, 66)
            assert.equal(actual.complete, true)
            assert.deepEqual(actual.results, [])
            observations.constant = { oldCount: oldConstant.length, actualCount: actual.results.length }
        }
    }
    return observations
}

const report = { potential: potential(), ranking: ranking(), theoretical: theoretical() }
process.stdout.write(JSON.stringify(report, null, 2) + '\n')
