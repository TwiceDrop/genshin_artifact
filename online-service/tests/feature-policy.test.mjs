import assert from 'node:assert/strict'
import test from 'node:test'
import { fixture } from './helpers.mjs'

test('分发管理可独立限制平台和更新号，取消后公开规则清空，旧草稿不能覆盖恢复', async t => {
    const f = await fixture()
    t.after(() => f.close())
    const token = f.config.dslAdminToken = 'synthetic-feature-admin'
    const path = '/v1/admin/feature-policy'
    const save = (revision, rules) => f.request(path, { method: 'PUT', token, headers: { Origin: f.base }, body: {revision, rules} })
    const read = () => f.request('/v1/feature-policy')
    assert.equal((await f.request(path)).status, 401)
    assert.equal((await f.request(path, {method:'PUT', body:{revision:1,rules:[]}})).status, 401)
    assert.deepEqual((await read()).body, {revision: 1, rules: []})
    const admin = await f.request(path, {token})
    assert.equal(admin.body.features.length, 10)
    const rule = { feature: 'online-axis', platform: 'android', min: '8.0.9.0', max: '8.0.10.0' }
    for (const rules of [[{...rule, feature:'unknown'}], [{...rule, platform:'ios'}], [rule, rule],
        [{...rule, min:'1.2.0'}], [{...rule, max:'8.0.8.0'}]]) {
        assert.equal((await save(1, rules)).status, 400)
    }
    const rules = [rule, {...rule, platform:'windows', min:null, max:null}]
    assert.equal((await save(1, rules)).status, 200)
    assert.deepEqual((await read()).body, {revision:2, rules})
    const axis = (platform, version) => f.request('/v1/axis-catalog', {
        headers: { 'X-Mona-Platform':platform, 'X-Mona-Update-Version':version },
    })
    assert.equal((await axis('android', '8.0.8.0')).status, 200)
    assert.equal((await axis('android', '8.0.9.0')).body.error.message, '该功能暂时不可用，请稍后再试。')
    assert.equal((await axis('android', '8.0.10.0')).status, 403)
    assert.equal((await axis('android', '8.0.11.0')).status, 200)
    assert.equal((await axis('windows', '8.0.11.0')).status, 403)
    assert.equal((await f.request('/v1/admin/axis-catalog', {token})).status, 200)
    assert.equal((await save(2, [])).status, 200)
    assert.equal((await save(2, rules)).status, 409)
    assert.deepEqual((await read()).body, {revision:3, rules:[]})
    assert.equal((await axis('windows', '8.0.11.0')).status, 200)
})
