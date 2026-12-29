import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import test from 'node:test'
import { fixture } from './helpers.mjs'

const path = '/v1/admin/client-version'
const admin = 'synthetic-dsl-admin-token'
const updateMessage = '当前版本无法使用在线服务，请更新到最新版本后重试。'
const headers = version => ({ 'X-Mona-Update-Version': version })

test('管理员切换三种规则，已登录的用户从下一次请求起受限，恢复后会话仍有效', async t => {
    const f = await fixture()
    t.after(() => f.close())
    f.config.dslAdminToken = admin
    const { sessionToken: token } = await f.login()
    const profile = version => f.request('/v1/me', { token, headers: version && headers(version) })
    const read = () => f.request(path, { token: admin })
    const save = (revision, mode, version) => f.request(path, {
        method: 'PUT', token: admin, headers: { Origin: f.base }, body: { revision, mode, version },
    })
    assert.deepEqual((await read()).body, { revision: 1, mode: 'off', version: null })
    assert.equal((await f.request(path, { token })).status, 401)
    assert.equal((await f.request(path, { token, method: 'PUT', body: {} })).status, 401)
    assert.equal((await save(1, 'minimum', '1.2.0')).status, 400)
    assert.equal((await save(1, 'minimum', '8.0.9.0')).status, 200)
    assert.equal((await save(1, 'off', null)).status, 409)
    assert.deepEqual((await read()).body, { revision: 2, mode: 'minimum', version: '8.0.9.0' })
    for (const value of [undefined, '8.0.8.9', '8.0.9', '8.0.10.x']) {
        const result = await profile(value)
        assert.equal(result.status, 403)
        assert.deepEqual(result.body.error, {
            code: 'CLIENT_UPDATE_REQUIRED', message: updateMessage, mode: 'minimum', requiredVersion: '8.0.9.0',
        })
    }
    assert.equal((await profile('8.0.9.0')).status, 200)
    assert.equal((await profile('8.0.10.0')).status, 200)
    assert.equal((await save(2, 'latest', '8.0.10.0')).status, 200)
    const outdated = await profile('8.0.9.0')
    assert.equal(outdated.status, 403)
    assert.equal(outdated.body.error.message, updateMessage)
    assert.equal((await profile('8.0.11.0')).status, 403)
    assert.equal((await profile('8.0.10.0')).status, 200)
    assert.equal((await save(3, 'off', null)).status, 200)
    assert.equal((await profile()).status, 200)
})

test('开启限制后，匿名目录、登录和同步均需更新号，管理员、公开分享页和反馈仍可用', async t => {
    const f = await fixture()
    t.after(() => f.close())
    f.config.dslAdminToken = admin
    const { sessionToken: token } = await f.login()
    const share = await f.request('/v1/shares', { token, method: 'POST', body: {
        kind: 'dsl', days: 7, requestId: randomUUID(),
        content: { character: 'Amber', title: '合成目标', source: 'result = 1', description: '合成描述' },
    } })
    assert.equal(share.status, 200)
    assert.equal((await f.request(path, { token: admin, method: 'PUT',
        body: { mode: 'latest', version: '8.0.1.0', revision: 1 } })).status, 200)
    for (const route of ['auth/register', 'auth/password/login', 'auth/email/request', 'shares']) {
        const result = await f.request('/v1/' + route, { method: 'POST', body: {}, token })
        assert.equal(result.body.error.code, 'CLIENT_UPDATE_REQUIRED', route)
        assert.equal(result.body.error.message, updateMessage, route)
    }
    for (const route of ['profiles', 'cookie-vaults', 'shares', 'dsl-catalog/Amber', 'dsl-catalog/manifest',
        'dsl-catalog/batch', 'dsl-shares/' + share.body.id, 'axis-catalog', 'axis-catalog/id']) {
        const result = await f.request('/v1/' + route, { token })
        assert.equal(result.body.error.code, 'CLIENT_UPDATE_REQUIRED', route)
        assert.equal(result.body.error.message, updateMessage, route)
    }
    for (const route of ['axis-catalog', 'dsl-catalog/Amber']) {
        const url = '/v1/admin/' + route
        assert.equal((await f.request(url, { token })).status, 401)
        assert.equal((await f.request(url, { token: admin })).status, 200)
    }
    const axisUrl = f.base + '/v1/axis-catalog'
    const origin = 'https://synthetic.example.test'
    const preflight = await fetch(axisUrl, { method: 'OPTIONS', headers: { Origin: origin,
        'Access-Control-Request-Method': 'GET', 'Access-Control-Request-Headers': 'x-mona-update-version' } })
    assert.equal(preflight.status, 204)
    assert.equal(preflight.headers.get('Access-Control-Allow-Origin'), '*')
    assert.match(preflight.headers.get('Access-Control-Allow-Headers'), /x-mona-update-version/i)
    assert.equal((await fetch(axisUrl, { headers: { Origin: origin, ...headers('8.0.1.0') } })).status, 200)
    assert.equal((await fetch(f.base + '/s/' + share.body.id)).status, 200)
    assert.equal((await f.request('/v1/legal')).status, 200)
    assert.equal((await f.request('/v1/feedback', { method: 'POST', body: {
        category: 'calc', description: '合成反馈：伤害对不上', version: '1.1.4', platform: 'windows',
    } })).status, 201)
    assert.equal((await f.request('/v1/auth/logout', { method: 'POST', token })).status, 200)
})
