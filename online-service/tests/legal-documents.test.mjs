import assert from 'node:assert/strict'
import test from 'node:test'
import { fixture } from './helpers.mjs'

test('the public GET returns editable legal text and only the DSL admin can save it', async t => {
    const service = await fixture()
    t.after(() => service.close())
    const token = 'synthetic-dsl-admin-token'
    service.config.dslAdminToken = token
    const publicResponse = await fetch(service.base + '/v1/legal', { headers: { Origin: 'https://synthetic.example.test' } })
    assert.equal(publicResponse.status, 200)
    assert.equal(publicResponse.headers.get('access-control-allow-origin'), '*')
    assert.equal(publicResponse.headers.get('cache-control'), 'no-store')
    const initial = await publicResponse.json()
    assert.match(initial.terms, /草稿，待开发者审定/)
    assert.match(initial.terms, /欢迎使用霜月工坊/)
    assert.match(initial.privacy, /本政策说明霜月工坊/)
    assert.match(initial.privacy, /在线服务保存的信息/)
    assert.deepEqual(Object.keys(initial).sort(), ['privacy', 'terms'])

    const admin = await service.request('/v1/admin/legal', { token })
    assert.equal(admin.status, 200)
    assert.equal(admin.body.revision, 1)
    const documents = { revision: admin.body.revision, terms: '合成协议', privacy: '合成隐私政策' }
    const save = options => service.request('/v1/admin/legal', { method: 'PUT', body: documents, ...options })
    assert.equal((await save({})).status, 401)
    const saved = await save({ token, headers: { Origin: service.base } })
    assert.equal(saved.status, 200)
    assert.deepEqual(saved.body, { ...documents, revision: 2 })
    assert.equal((await save({ token })).status, 409)
    assert.deepEqual((await service.request('/v1/legal')).body, { terms: documents.terms, privacy: documents.privacy })
    assert.equal((await service.request('/v1/me')).status, 401)
})
