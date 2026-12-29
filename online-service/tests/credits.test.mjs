import assert from 'node:assert/strict'
import test from 'node:test'
import { fixture } from './helpers.mjs'

test('credits publish in order, with admin-only edits and no stale overwrites', async t => {
    const service = await fixture()
    t.after(() => service.close())
    const token = 'synthetic-credits-admin'
    service.config.dslAdminToken = token
    const admin = '/v1/admin/credits'
    const read = () => service.request('/v1/credits')
    const initial = await fetch(service.base + '/v1/credits', { headers: { Origin: 'https://synthetic.example.test' } })
    assert.equal(initial.headers.get('access-control-allow-origin'), '*')
    assert.equal(initial.headers.get('cache-control'), 'no-store')
    assert.deepEqual(await initial.json(), {
        intro: '感谢每一位支持莫娜占卜铺、分享建议和参与测试的旅行者。',
        sponsors: [], specialThanks: [], contributors: [],
    })
    const content = {
        intro: '',
        sponsors: [{ name: '乙', badge: '星光', badgeTone: 'sky' }, { name: '甲', badge: '', badgeTone: 'gold' }],
        specialThanks: [{ name: '测试🌙' }], contributors: [{ name: '<b>合成</b>' }],
    }
    const save = (value, options) => service.request(admin, {
        method: 'PUT', body: { revision: 1, content: value }, token, headers: { Origin: service.base }, ...options,
    })
    assert.equal((await service.request(admin)).status, 401)
    assert.equal((await save(content, { token: 'wrong' })).status, 401)
    assert.equal((await save(content, { headers: { Origin: 'https://synthetic.example.test' } })).status, 403)
    for (const invalid of [{ intro: 0 }, { contributors: null }, { specialThanks: [{ name: ' ' }] },
        { sponsors: [null] }, { sponsors: [{ name: '甲', badge: '光', badgeTone: 'other' }] }]) {
        assert.equal((await save({ ...content, ...invalid })).status, 400)
    }
    assert.deepEqual(await save(content), { status: 200, body: { revision: 2, content } })
    assert.equal((await save({ ...content, intro: '旧版本' })).status, 409)
    assert.deepEqual((await service.request(admin, { token })).body, { revision: 2, content })
    assert.deepEqual((await read()).body, content)
})
