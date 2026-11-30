import test from 'node:test'
import assert from 'node:assert/strict'
import http from 'node:http'
import { once } from 'node:events'
import { fixture } from './helpers.mjs'
import { FEEDBACK_CAPACITY, FEEDBACK_RATE } from '../src/feedback.mjs'

const ADMIN = 'synthetic-admin-token'
const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4])
const DEBUG = Buffer.from('{"synthetic":true}')
const submission = (overrides = {}) => ({ category: 'calc', description: '合成反馈：伤害对不上', version: '7.2.06', platform: 'windows', ...overrides })
const attachments = () => ({
    screenshots: [{ name: '合成 (1).png', type: 'image/png', data: PNG.toString('base64') }],
    debug: { name: 'mona-debug.json', data: DEBUG.toString('base64') },
})
const DAY = 86400000

async function setup(t) {
    const f = await fixture(); t.after(() => f.close())
    f.config.usageStatsAdminToken = ADMIN
    const post = (body, headers) => f.request('/v1/feedback', { method: 'POST', body, headers })
    const admin = (path, options = {}) => f.request(`/v1/admin/feedback${path}`, { token: ADMIN, ...options })
    return { f, post, admin }
}

test('a submission is stored as sent and its attachments come back byte for byte', async t => {
    const { f, post, admin } = await setup(t)
    const created = await post(submission({ description: ' 第一行\r\n第二行\u0007 ', expected: '游戏里 42 万', contact: '合成昵称', patch: '3', ...attachments() }))
    assert.equal(created.status, 201)
    assert.deepEqual(created.body, { id: 1 })
    const list = await admin('')
    assert.deepEqual(list.body.counts, { new: 1, doing: 0, done: 0, ignored: 0 })
    assert.deepEqual([list.body.total, list.body.items[0].attachmentCount, list.body.items[0].category], [1, 2, 'calc'])
    const detail = (await admin('/1')).body
    assert.equal(detail.description, '第一行\n第二行')
    assert.deepEqual([detail.expected, detail.contact, detail.patch, detail.status, detail.note], ['游戏里 42 万', '合成昵称', '3', 'new', ''])
    assert.deepEqual(detail.attachments.map(a => [a.kind, a.name, a.type, a.size]),
        [['screenshot', '合成 (1).png', 'image/png', PNG.length], ['debug', 'mona-debug.json', 'application/octet-stream', DEBUG.length]])
    for (const [attachment, bytes] of [[detail.attachments[0], PNG], [detail.attachments[1], DEBUG]]) {
        const response = await fetch(`${f.base}/v1/admin/feedback/1/attachments/${attachment.id}`, { headers: { Authorization: `Bearer ${ADMIN}` } })
        assert.equal(response.status, 200)
        assert.match(response.headers.get('content-disposition'), /^attachment; filename\*=UTF-8''/)
        assert.equal(response.headers.get('x-content-type-options'), 'nosniff')
        assert.deepEqual(Buffer.from(await response.arrayBuffer()), bytes)
    }
})

test('invalid submissions are rejected and store nothing', async t => {
    const { f, post } = await setup(t)
    const cases = [
        [{ category: 'nope' }, '问题类型不正确'],
        [{ description: '太短了' }, '问题描述至少 5 个字'],
        [{ description: '字'.repeat(2001) }, '问题描述最多 2000 字'],
        [{ contact: 'c'.repeat(61) }, '联系方式最多 60 字'],
        [{ platform: 'ios' }, '平台不正确'],
        [{ screenshots: Array(4).fill(attachments().screenshots[0]) }, '截图最多 3 张'],
        [{ screenshots: [{ name: 'a.png', type: 'image/png', data: DEBUG.toString('base64') }] }, '截图内容和类型不一致'],
        [{ screenshots: [{ name: 'a.svg', type: 'image/svg+xml', data: DEBUG.toString('base64') }] }, '截图只支持 PNG、JPEG、WebP'],
        [{ debug: { name: 'd.json', data: '***' } }, 'Debug 导出包内容不是 base64'],
    ]
    for (const [override, message] of cases) {
        const result = await post(submission(override))
        assert.deepEqual([result.status, result.body.error.message], [400, message])
    }
    assert.equal((await f.pool.query('SELECT count(*)::int AS n FROM feedback')).rows[0].n, 0)
})

test('one address is limited per hour, including rejected submissions', async t => {
    const { f, post } = await setup(t)
    for (let i = 0; i < FEEDBACK_RATE.requestsPerWindow - 1; i++) assert.equal((await post(submission())).status, 201)
    assert.equal((await post(submission({ category: 'nope' }))).status, 400)
    assert.equal((await post(submission())).status, 429)
    f.advance(3600000)
    assert.equal((await post(submission())).status, 201)
})

test('the admin interface needs the token and allows only same-origin browser writes', async t => {
    const { f, post, admin } = await setup(t)
    await post(submission(attachments()))
    for (const path of ['', '/1', '/1/attachments/1']) {
        assert.equal((await f.request(`/v1/admin/feedback${path}`)).status, 401)
        assert.equal((await f.request(`/v1/admin/feedback${path}`, { token: 'wrong' })).status, 401)
    }
    assert.equal((await f.request('/v1/admin/feedback/1', { method: 'DELETE' })).status, 401)
    const patch = origin => admin('/1', { method: 'PATCH', body: { status: 'doing' }, headers: { Origin: origin } })
    assert.equal((await patch('https://elsewhere.example')).status, 403)
    assert.equal((await patch(f.base)).status, 200)
    assert.equal((await admin('/9')).status, 404)
    assert.equal((await admin('/1', { method: 'PATCH', body: { status: 'nope' } })).status, 400)
})

test('attachments of closed feedback are removed after 90 days and the text stays', async t => {
    const { f, post, admin } = await setup(t)
    await post(submission(attachments()))
    await post(submission(attachments()))
    const closed = (await admin('/1', { method: 'PATCH', body: { status: 'done', note: '合成备注' } })).body
    assert.equal(closed.closedAt, '2026-11-07T00:00:00.000Z')
    // A later note or switching to the other closed status keeps the closing date.
    f.advance(DAY)
    assert.equal((await admin('/1', { method: 'PATCH', body: { status: 'ignored' } })).body.closedAt, closed.closedAt)
    // Reopening clears it, so the second item is never due.
    await admin('/2', { method: 'PATCH', body: { status: 'done' } })
    assert.equal((await admin('/2', { method: 'PATCH', body: { status: 'doing' } })).body.closedAt, null)
    f.advance(89 * DAY - 1000)
    await f.maintenance.run()
    assert.equal((await admin('/1')).body.attachments.length, 2)
    f.advance(1000)
    await f.maintenance.run()
    const purged = (await admin('/1')).body
    assert.deepEqual([purged.attachments, purged.note, purged.description], [[], '合成备注', '合成反馈：伤害对不上'])
    assert.equal(purged.purgedAt, '2027-02-05T00:00:00.000Z')
    assert.equal((await admin('/2')).body.attachments.length, 2)
})

test('deleting a feedback removes its attachments, and the admin page files are served', async t => {
    const { f, post, admin } = await setup(t)
    await post(submission(attachments()))
    assert.deepEqual((await admin('/1', { method: 'DELETE' })).body, { ok: true })
    assert.equal((await f.pool.query('SELECT count(*)::int AS n FROM feedback_attachments')).rows[0].n, 0)
    for (const path of ['/admin/feedback', '/admin/feedback.js', '/admin/feedback.css', '/admin/feedback-rules.mjs']) {
        // Module scripts are requested with an Origin header.
        const response = await fetch(f.base + path, { headers: { Origin: f.base } })
        assert.equal(response.status, 200, path)
        assert.match(response.headers.get('content-security-policy'), /img-src 'self' blob:/)
    }
})

test('stalled large uploads are limited in total and per address, and text feedback still gets in', async t => {
    const { f, post } = await setup(t)
    f.config.trustProxy = true
    const from = address => ({ 'X-Forwarded-For': address })
    // Larger than FEEDBACK_CAPACITY.smallBytes once encoded.
    const large = submission({ debug: { name: 'd.json', data: 'A'.repeat(FEEDBACK_CAPACITY.smallBytes) } })
    const pause = () => new Promise(resolve => setTimeout(resolve, 200))
    // An upload that sends its headers and the start of a large body, then stalls.
    const stalled = []
    const stall = async address => {
        const request = http.request(f.base + '/v1/feedback', { method: 'POST',
            headers: { 'Content-Type': 'application/json', 'Content-Length': 1000000, ...from(address) } })
        request.on('error', () => {})
        request.write('{')
        await once(request, 'socket')
        await pause()
        stalled.push(request)
    }
    await stall('192.0.2.1')
    const same = await post(large, from('192.0.2.1'))
    assert.deepEqual([same.status, same.body.error.message], [503, '提交的人太多，请稍后再试'])
    assert.equal((await post(large, from('192.0.2.2'))).status, 201)
    await stall('192.0.2.2')
    assert.equal((await post(large, from('192.0.2.3'))).status, 503)
    assert.equal((await post(submission(), from('192.0.2.3'))).status, 201)
    assert.equal((await post(submission(), from('192.0.2.1'))).status, 201)
    for (const request of stalled) request.destroy()
    await pause()
    assert.equal((await post(large, from('192.0.2.1'))).status, 201)
})

test('a full attachment store refuses attachments but still takes text', async t => {
    const { f, post, admin } = await setup(t)
    assert.equal((await post(submission(attachments()))).status, 201)
    // Stand in for gigabytes of earlier uploads: only the recorded sizes count.
    await f.pool.query("UPDATE feedback_attachments SET size = $1 WHERE kind = 'screenshot'", [FEEDBACK_CAPACITY.attachmentBytes - DEBUG.length - 1])
    const full = await post(submission(attachments()))
    assert.deepEqual([full.status, full.body.error.message], [503, '附件空间已满，请去掉附件后再提交'])
    assert.equal((await post(submission())).status, 201)
    assert.equal((await admin('?status=all')).body.total, 2)
})
