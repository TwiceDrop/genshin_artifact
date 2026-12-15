import { nativeEnabled, nativeDevices, nativeRequest } from '../../src/native/client.mjs'
import { nativePotential, nativeArtifactRank, nativeTheoreticalSet } from '../../src/native/artifacts.mjs'
import { marksCase } from './marks.mjs'
import { rosterCase } from './roster.mjs'
import { prepareAscensionInference } from '../../src/native/ascension.mjs'

const timings = ['prepare_us', 'evaluate_us', 'return_us', 'elapsed_us']
const encodedBytes = value => new TextEncoder().encode(JSON.stringify(value)).byteLength
function check(value, message) {
    if (!value) throw new Error(message)
}

function compare(actual, expected, path) {
    if (actual === expected) return
    if (actual && expected && typeof actual === 'object' && typeof expected === 'object') {
        check(Array.isArray(actual) === Array.isArray(expected), 'container ' + path)
        check(Object.keys(actual).length === Object.keys(expected).length, 'key count ' + path)
        for (const key of Object.keys(expected)) compare(actual[key], expected[key], path + '.' + key)
        return
    }
    throw new Error(path + ' got ' + actual + ' expected ' + expected)
}

async function rejects(request, options, stage, field) {
    try {
        await nativeRequest(request, options)
    } catch (error) {
        compare(error.stage, stage, 'stage')
        compare(error.field, field, 'field')
        check(error.reason, 'missing error reason')
        return
    }
    throw new Error('unexpected success ' + request.operation)
}

async function run() {
    check(nativeEnabled(), 'native client disabled')
    check(typeof WebAssembly === 'undefined', 'probe requires isolated native execution')
    const started = performance.now()
    const devices = await nativeDevices()
    const discovery = performance.now() - started
    const index = new URL(location.href).searchParams.get('adapter')
    const desktop = index !== null
    if (desktop) {
        check(devices.cpu && !devices.gpu_error, 'device enumeration ' + JSON.stringify(devices))
        check(devices.gpu.some(gpu => gpu.index === Number(index) && !gpu.unavailable), 'unavailable adapter ' + index)
    } else {
        compare(devices, { cpu: true, gpu: [], gpu_error: null }, 'devices')
    }
    const cases = await (await fetch('cases.json')).json()
    const payload = JSON.stringify(cases.map(({request, mode}) => ({request, mode})))
    const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(payload))
    const requestHash = Array.from(new Uint8Array(digest), b => b.toString(16).padStart(2, '0')).join('')
    const stats = []
    for (const { request, expected, mode } of cases) {
        const name = mode ? request.operation + '.' + mode : request.operation
        const progress = []
        const before = performance.now()
        const options = { onProgress: p => progress.push(p) }
        let result, raw
        if (mode) {
            const invoke = request.operation === 'roster' ? rosterCase : marksCase
            result = await invoke(mode, async call => {
                compare(JSON.parse(JSON.stringify(call)), request, 'profile.' + name)
                raw = await nativeRequest(call, options)
                return raw
            })
        } else if (name === 'potential') {
            result = await nativePotential(request.inventory, request.pf, options)
        } else if (name === 'artifact_rank') {
            result = await nativeArtifactRank(request.input.character, request.input.weapon, request.goal, request.inventory, options)
        } else {
            result = await nativeRequest(request, options)
        }
        const elapsed = performance.now() - before
        const row = {
            name, ms: +elapsed.toFixed(2), updates: progress.length,
            sent: encodedBytes(request), received: encodedBytes(raw ?? result),
        }
        if (['search', 'joint', 'joint_batch'].includes(name)) {
            check(progress.at(-1)?.complete, 'missing final progress ' + name)
            row.native_us = timings.reduce((s, k) => s + (result[k] ?? 0), 0)
            for (const key of timings) { delete expected[key]; delete result[key] }
        }
        if (name === 'curve' || name === 'theoretical_set') check(progress.at(-1)?.complete, 'missing final progress ' + name)
        if (name === 'curve') compare(progress.at(-1)?.detail.point, expected.points.at(-1), 'curve.final')
        if (name === 'validate_dsl') compare(result, true, 'validate_dsl')
        if (name === 'build_previews') {
            check(result.length === 3 && result.every(r => r.results?.length && r.attributes?.length), 'incomplete build preview')
            compare(result[0], result[2], 'unequipped build after swap')
            check(result[1].recharge > result[0].recharge, 'gear change did not reach build preview')
        }
        if (name === 'support') compare(result.sources[0].effectNames, ['QiqiTalent2StellarConduct','QiqiC6StellarConduct'], name)
        if (name === 'dynamic_score') {
            row.native_us = Math.round(result.timing.totalMs * 1000)
            for (const key of ['referenceMs','totalMs']) { delete expected.timing[key]; delete result.timing[key] }
        }
        if (name === 'ascension_hp') {
            const infer = await prepareAscensionInference(() => { throw new Error('legacy ascension lookup') })
            const role = {name:'Illuga', level:80}
            check(infer(role,null,10602) === false && infer(role,null,11134) === true, 'ascension decision')
        }
        if (name === 'theoretical_set') {
            const rows = await nativeTheoreticalSet(request.input, request.goal, {seed: request.seed})
            compare(rows, expected.results, 'theoretical_set.seeded')
        }
        compare(result, expected, name)
        stats.push(row)
    }
    // Compare warm IPC timings for a small request, a large input, a large
    // output and a batched score with native phase timing. No timing floor.
    const warm = []
    for (const name of ['panel','potential','rotation','joint_batch']) {
        const { request, expected } = cases.find(x => x.request.operation === name)
        const samples = [], core = []
        for (let i = 0; i < 7; i++) {
            const before = performance.now()
            const value = await nativeRequest(request)
            samples.push(performance.now() - before)
            if (name === 'joint_batch') {
                core.push(timings.reduce((s, key) => s + (value[key] ?? 0), 0))
                for (const key of timings) delete value[key]
            }
            compare(value, expected, 'warm.' + name)
        }
        samples.sort((a,b) => a-b)
        warm.push({name, median_ms:+samples[3].toFixed(2), min_ms:+samples[0].toFixed(2),
            max_ms:+samples[6].toFixed(2), native_median_us:core.sort((a,b) => a-b)[3]})
    }
    await rejects({ operation: 'invalid' }, {}, 'decode', 'request')
    const graphics = { backend: 'gpu', adapter: Number(index) }
    await rejects(cases[0].request, graphics, 'input', desktop ? 'gpu.operation' : 'backend')
    if (desktop) {
        for (const { request, expected } of cases.filter(x => ['joint', 'joint_batch'].includes(x.request.operation))) {
            const progress = []
            const before = performance.now()
            const actual = await nativeRequest(request, { ...graphics, onProgress: p => progress.push(p) })
            const ms = performance.now() - before
            check(progress.at(-1)?.complete && actual.complete, 'incomplete GPU progress')
            check(actual.backend === 'rust_cpu_events_d3d11_f64' && actual.adapter.index === graphics.adapter, 'wrong device')
            compare(actual.results || actual.rows, expected.results || expected.rows, 'gpu.' + request.operation)
            stats.push({ name: 'gpu.' + request.operation, ms: +ms.toFixed(2), updates: progress.length })
        }
    }
    const request = cases.find(x => x.request.operation === 'joint').request
    const controller = new AbortController()
    const cancelInput = { ...request, roles: undefined, max_evaluations: 10000, threads: 2 }
    let when, last
    const partial = await nativeRequest(cancelInput, {
        signal: controller.signal,
        onProgress(p) {
            last = p
            if (p.evaluated && !controller.signal.aborted) {
                when = performance.now()
                controller.abort()
            }
        },
    })
    const stop = performance.now() - when
    check(partial.cancelled && !partial.global_optimum && last.cancelled, 'incomplete cancellation')
    check(partial.evaluated > 0 && partial.evaluated < cancelInput.max_evaluations, 'unbounded cancellation')
    check(partial.results.length > 0 && partial.rechecked === partial.results.length, 'missing retained results')
    const final = await nativeRequest(request)
    compare(final.results, cases.find(x => x.request.operation === 'joint').expected.results, 'after cancel')
    return { ok: true, request_sha256: requestHash, ready_epoch_ms: Math.round(performance.timeOrigin + started),
        page_ms: +started.toFixed(2), discovery_ms: +discovery.toFixed(2), stats, warm,
        stop_ms: +stop.toFixed(2), evaluated: partial.evaluated, retained: partial.rechecked }
}

run().then(result => { window.nativeProbe = result }, error => {
    window.nativeProbe = { ok: false, message: String(error), stack: error.stack }
})
