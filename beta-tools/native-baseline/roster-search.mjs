// Run from the repository root with Node 22+ and a release kuutar_core binary.
// node beta-tools/native-baseline/roster-search.mjs --input <mona-uid.json> --binary <kuutar_core> --output <metrics.json>
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { createHash } from 'node:crypto'
import { availableParallelism, cpus } from 'node:os'
import assert from 'node:assert/strict'
import ts from 'typescript'
import characters from '../../src/assets/_gen_character.js'
import weapons from '../../src/assets/_gen_weapon.js'
import { nativeTargetFunctionData as targets } from '../../src/assets/target_function.js'
import { nativeInput } from '../../src/native/input.mjs'
import { singleSearchArtifactConfig } from '../../src/algorithms/single-artifact-effects.mjs'

const { values } = parseArgs({ options: {
    input: { type: 'string' }, binary: { type: 'string' },
    output: { type: 'string' }, roles: { type: 'string' },
    rounds: { type: 'string', default: '7' }, 'min-level': { type: 'string', default: '16' },
} })
const level = Number(values['min-level'])
const rounds = Number(values.rounds)
const output = resolve(values.output)
const binary = resolve(values.binary)
assert(Number.isInteger(level) && level >= 0 && level <= 20)
assert(Number.isInteger(rounds) && rounds > 0)
assert.notEqual(output, resolve(values.input))
assert.notEqual(output, binary)

const player = JSON.parse(readFileSync(values.input, 'utf8'))
assert.equal(player.format, 'mona-uid')
const presets = new Map(player.characters.filter(r => r.preset).map(({ preset }) => [preset.character.name, preset]))
const local = path => new URL('../../' + path, import.meta.url)
const labels = JSON.parse(readFileSync(local('src/i18n/generated/zh-cn.json'), 'utf8'))

// Load the application's converter. Only source from the repository is
// transpiled. The exported inventory stays JSON, never executable code.
const converter = readFileSync(local('src/utils/converter.ts'), 'utf8')
    .replace("'@/assets/_gen_artifact'", JSON.stringify(local('src/assets/_gen_artifact.js').href))
const js = ts.transpile(converter, { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.ES2020 })
const { convertArtifact } = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'))
const inventory = player.artifacts.filter(a => !a.omit && a.level >= level).map(convertArtifact)
assert.equal(new Set(inventory.map(a => a.id)).size, inventory.length)
const sizes = ['Flower', 'Feather', 'Sand', 'Goblet', 'Head'].map(s => inventory.filter(a => a.slot === s).length)
const count = sizes.reduce((a, b) => a * b, 1)
assert(Number.isSafeInteger(count) && count >= 100)
const roles = values.roles ? values.roles.split(',') : Object.keys(characters)

// Match src/import/manual-roster-character.js, src/assets/weapon.js and
// src/assets/target_function.js. The benchmark always resets the objective
// to the software default, even if an imported preset saved a different one.
function defaults(name, fields) {
    return fields?.length ? { [name]: Object.fromEntries(fields.map(c => [c.name, c.default])) } : 'NoConfig'
}
function manual(role) {
    const meta = characters[role]
    const w = Object.values(weapons).filter(w => w.type === meta.weapon)
        .sort((a, b) => b.star - a.star || a.name.localeCompare(b.name))[0]
    return {
        character: { name: role, level: 90, ascend: false, constellation: 0,
            skill1: 7, skill2: 7, skill3: 7, params: defaults(role, meta.config) },
        weapon: { name: w.name, level: 90, ascend: false, refine: 1, params: defaults(w.name, w.configs) },
        buffs: [],
    }
}
function requestFor(role) {
    const { character, weapon, buffs } = presets.get(role) ?? manual(role)
    const list = Object.values(targets)
    const target = list.find(t => t.for === role) ?? list.find(t => t.for === 'common')
    const goal = { name: target.name, params: defaults(target.name, target.config), use_dsl: false, dsl_source: '' }
    const input = nativeInput({
        character, weapon, artifacts: [], buffs, enemy: null,
        artifact_config: singleSearchArtifactConfig({}, role, buffs),
    })
    const constraint = { set_mode: 'Any', hp_min: 0, atk_min: 0, def_min: 0,
        em_min: 0, recharge_min: 0, crit_min: 0, crit_dmg_min: 0 }
    return { operation: 'search', input, goal, inventory, constraint,
        algorithm: 'bounded', limit: 100, verify: false, allow_partial: true, auto_threads: true }
}

const median = series => {
    const x = [...series].sort((a, b) => a - b)
    return (x[Math.floor(x.length / 2)] + x[Math.floor((x.length - 1) / 2)]) / 2
}
const report = {
    started: new Date().toISOString(), cpu: cpus()[0].model, logical: availableParallelism(),
    core: createHash('sha256').update(readFileSync(binary)).digest('hex'), node: process.version,
    level, inventory: inventory.length, sizes, count, rounds, warmup: 1, expected: roles.length,
    rows: [], errors: [],
}
mkdirSync(dirname(output), { recursive: true })
const save = () => writeFileSync(output, JSON.stringify(report, null, 2) + '\n')
const engine = spawn(binary, ['--json-lines'], { windowsHide: true, stdio: ['pipe', 'pipe', 'inherit'] })
const exit = once(engine, 'exit')
const lines = createInterface({ input: engine.stdout })[Symbol.asyncIterator]()
async function measure(role) {
    const request = requestFor(role)
    const target = targets[request.goal.name]
    const runs = []
    let reference
    for (let i = 0; i <= rounds; i++) {
        const start = performance.now()
        engine.stdin.write(JSON.stringify(request) + '\n')
        const line = await lines.next()
        if (line.done) throw Error('Native process closed during ' + role)
        const reply = JSON.parse(line.value)
        const wall = performance.now() - start
        if (reply.error) throw Error([reply.error.stage, reply.error.field, reply.error.reason].join(' / '))
        const { complete, candidates, covered, evaluated, matched, rows, rechecked, threads_used: threads,
            pruned_by_rank: rank, pruned_by_stats: stats, pruned_by_set: sets } = reply
        assert(complete && covered === count && candidates === count)
        assert.equal(evaluated + rank + stats + sets, count)
        assert.equal(rows.length, 100)
        assert.equal(rechecked, rows.length)
        reference ??= rows
        assert.deepEqual(rows, reference)
        if (i > 0) runs.push({ wall, kernel: reply.evaluate_us / 1000, prepare: reply.prepare_us / 1000,
            finish: reply.return_us / 1000, evaluated, matched, rank, stats, sets, threads })
    }
    const summary = Object.fromEntries(Object.keys(runs[0]).map(k => [k, median(runs.map(r => r[k]))]))
    return {
        role, label: labels[characters[role].nameLocale], element: characters[role].element,
        target: target.name, goal: labels[target.nameLocale], common: target.for === 'common',
        preset: presets.has(role), summary, worst: Math.max(...runs.map(r => r.wall)), runs,
    }
}

try {
    console.log('inventory', inventory.length, sizes.join(' x '), count, 'roles', roles.length)
    for (const [i, role] of roles.entries()) {
        try {
            const result = await measure(role)
            report.rows.push(result)
            const s = result.summary
            console.log(i + 1, role, result.target, s.wall.toFixed(3), 'ms', s.matched, 'scored', s.rank, 'pruned')
        } catch (err) {
            // Keep failures visible without persisting private rows or IDs.
            console.error(role, err.message.slice(0, 240))
            report.errors.push(role)
            process.exitCode = 1
            if (engine.exitCode !== null) throw err
        } finally {
            save()
        }
    }
    report.finished = new Date().toISOString()
    save()
} finally {
    engine.stdin.end()
    const [code] = await exit
    assert.equal(code, 0)
}
