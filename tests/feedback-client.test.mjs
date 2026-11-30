import test from 'node:test'
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { createLocalServer } from '../server/local.mjs'
import { forwardFeedback } from '../server/feedback-forward.mjs'
import { desktopFeedbackSender, nativeFeedbackSender } from '../src/platform/feedback-transport.mjs'

const body = { category: 'calc', description: '合成反馈：伤害对不上', version: '7.2.06', platform: 'windows' }

test('the local server forwards a submission with a large attachment, only to the feedback path', async t => {
    const real = globalThis.fetch, calls = []
    globalThis.fetch = async (url, options) => {
        if (url.hostname !== 'feedback.example.test') return real(url, options)
        calls.push({ url: url.href, body: JSON.parse(options.body) })
        return new Response(JSON.stringify({ id: 7 }), { status: 201 })
    }
    const server = createLocalServer()
    server.listen(0, '127.0.0.1')
    await once(server, 'listening')
    t.after(() => { globalThis.fetch = real; server.closeAllConnections(); server.close() })
    const large = { ...body, debug: { name: 'd.json', data: 'A'.repeat(8 * 1024 * 1024) } }
    const send = desktopFeedbackSender('https://feedback.example.test', `http://127.0.0.1:${server.address().port}`)
    assert.deepEqual(await send(large), { id: 7 })
    assert.equal(calls.length, 1)
    assert.equal(calls[0].url, 'https://feedback.example.test/v1/feedback')
    assert.deepEqual(calls[0].body, large)
    await assert.rejects(forwardFeedback('http://feedback.example.test', body), /反馈地址必须是 https/)
})

test('the Android sender posts natively and reports the server reason', async () => {
    const calls = []
    let answer = { status: 201, data: { id: 3 } }
    const send = nativeFeedbackSender('https://feedback.example.test/', async options => { calls.push(options); return answer })
    assert.deepEqual(await send(body), { id: 3 })
    assert.equal(calls[0].url, 'https://feedback.example.test/v1/feedback')
    assert.equal(calls[0].headers.Authorization, undefined, 'no online account session is sent')
    answer = { status: 429, data: '{"error":{"message":"提交过于频繁，请稍后再试"}}' }
    await assert.rejects(send(body), /提交过于频繁/)
})
