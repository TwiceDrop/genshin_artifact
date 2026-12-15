import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createNativeClient, nativeEnabled, nativeRequest } from '../src/native/client.mjs'

test('the default build does not opt into a native host', async () => {
    assert.equal(nativeEnabled(), process.env.VUE_APP_KUUTAR_NATIVE === '1')
    await assert.rejects(nativeRequest({ operation: 'panel' }), { stage: 'ipc', field: 'platform' })
})

test('cancel one native job, preserve its rows, and isolate simultaneous progress and listeners', async () => {
    const events = [], active = new Map(), closed = []
    const transport = {
        async open(notify) {
            let id
            return {
                run(job) {
                    id = job.id
                    return new Promise(resolve => active.set(id, { notify, resolve, job }))
                },
                close() { closed.push(id) },
            }
        },
        async cancel(id) { active.get(id).resolve({ cancelled: true, rows: [1] }) },
    }
    const run = createNativeClient(transport)
    const stop = new AbortController()
    const a = run({ operation: 'joint' }, { signal: stop.signal, onProgress: p => events.push(p) })
    const b = run({ operation: 'joint' }, { backend: 'gpu', adapter: 0 })
    await Promise.resolve()
    const [x, y] = [...active.values()]
    assert.equal(x.job.backend, 'cpu')
    assert.equal(y.job.adapter, 0)
    x.notify({ id: y.job.id, progress: 2 })
    x.notify({ id: x.job.id, progress: 1 })
    y.resolve({ cancelled: false, rows: [2] })
    stop.abort()
    assert.deepEqual(await a, { cancelled: true, rows: [1] })
    assert.deepEqual(await b, { cancelled: false, rows: [2] })
    assert.deepEqual(events, [1])
    assert.deepEqual(new Set(closed), new Set(active.keys()))
})

test('early cancellation and native failures never dispatch an alternate backend', async () => {
    let count = 0
    const run = createNativeClient({
        async open() {
            return { async run() { count++; throw { stage: 'dsl', field: 'source[2:4]', reason: 'unknown name' } } }
        },
    })
    await assert.rejects(run({}, { signal: AbortSignal.abort() }), { name: 'AbortError' })
    await assert.rejects(run({}), { stage: 'dsl', field: 'source[2:4]', reason: 'unknown name' })
    assert.equal(count, 1)
})
