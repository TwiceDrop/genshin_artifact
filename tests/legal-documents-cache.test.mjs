import assert from 'node:assert/strict'
import test from 'node:test'
import { createLegalDocumentsLoader } from '../src/platform/legal-documents.mjs'

test('both documents share one request and a persistent three-day cache', async () => {
    const values = new Map()
    const storage = { getItem: key => values.get(key) ?? null, setItem: (key, value) => values.set(key, value) }
    const hour = 60 * 60 * 1000
    let time = 0, calls = 0
    const options = { storage, now: () => time, async fetchImpl(url, request) {
        assert.equal(url, 'https://mona.twicedrop.cn/v1/legal')
        assert.equal(request.method, 'GET')
        assert.equal(request.credentials, 'omit')
        const documents = { terms: `合成协议 ${++calls}`, privacy: `合成隐私 ${calls}` }
        return new Response(JSON.stringify(documents))
    } }

    const load = createLegalDocumentsLoader(options)
    const [terms, privacy] = await Promise.all([load(), load()])
    assert.equal(calls, 1)
    assert.deepEqual(terms, privacy)
    time = 72 * hour - 1
    const restartedApp = createLegalDocumentsLoader(options)
    assert.deepEqual(await restartedApp(), terms)
    assert.equal(calls, 1)
    time += 1
    assert.deepEqual(await restartedApp(), { terms: '合成协议 2', privacy: '合成隐私 2' })
    assert.equal(calls, 2)
    assert.equal(values.size, 1)
})
