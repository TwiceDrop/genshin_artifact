import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { publicAccount } from '../server/cookie.mjs'
import { isPublicDslPath, withDefaultCloudUrl } from '../server/cloud-config.mjs'
import * as cloudResponse from '../server/cloud-response.mjs'
import { CloudGateway } from '../server/cloud.mjs'
import { createLocalServer } from '../server/local.mjs'
import { cloudApi } from '../src/platform/cloud.mjs'
import { loadOnlineAxisCatalog, loadOnlineAxis } from '../src/platform/online-axis-catalog.mjs'

process.env.VUE_APP_MONA_CLOUD_URL = 'https://cloud.example.test'
process.env.MONA_UPDATE_VERSION = '8.0.10.2'

test('桌面云请求经本机服务转发更新号，在线四人轴列表和详情直连也携带更新号', async t => {
    const requests = []
    const cloudGateway = new CloudGateway({
        sessionStore: { get: async () => ({ url: 'https://cloud.example.test' }) },
        fetcher: async (url, options) => { requests.push(options); return Response.json({ roles: [] }) },
    })
    const server = createLocalServer({ cloudGateway })
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
    t.after(() => new Promise(resolve => server.close(resolve)))
    const fetchImpl = globalThis.fetch
    t.mock.method(globalThis, 'fetch', (url, options) => {
        if (url.startsWith('/api/')) return fetchImpl('http://127.0.0.1:' + server.address().port + url, options)
        requests.push(options)
        return Response.json({ entries: [], axis: {} })
    })
    await cloudApi('v1/dsl-catalog/manifest')
    await loadOnlineAxisCatalog()
    await loadOnlineAxis('synthetic')
    assert.deepEqual(requests.map(item => new Headers(item.headers).get('x-mona-update-version')),
        ['8.0.10.2', '8.0.10.2', '8.0.10.2'])
    assert.deepEqual(requests.map(item => new Headers(item.headers).get('x-mona-platform')),
        ['windows', 'windows', 'windows'])
})

test('cloud mobile keeps sessions and the derived Cookie key in its native vault and hands the selected Cookie only to the page', async () => {
    let vault = '{}', failMe = false, releaseVerify, revisionResponse
    const originalGameVault = JSON.stringify({ version: 1, accounts: [
        { id: '1', accountUid: '1', platform: 'miyoushe', cookie: 'synthetic-cn-cookie', roles: [], device: 'synthetic-device' },
        { id: 'hoyolab:2', accountUid: '2', platform: 'hoyolab', cookie: 'synthetic-os-cookie', roles: [] },
    ] })
    const requests = [], token = '00000000-0000-4000-8000-000000000001.synthetic-session-secret'
    const user = { id: 'synthetic-user', email: 'synthetic@example.test' }
    const mock = {
        publicAccount, isPublicDslPath, withDefaultCloudUrl, ...cloudResponse,
        MonaLocal: { readCloudVault: async () => ({ text: vault }), writeCloudVault: async ({ text }) => { vault = text }, readVault: async () => ({ text: originalGameVault }) },
        CapacitorHttp: { request: async request => {
            requests.push(request)
            const path = new URL(request.url).pathname
            assert.equal(request.disableRedirects, true)
            if (path === '/v1/profiles/fixture/revisions') return revisionResponse
            if (path === '/v1/auth/email/verify') {
                if (releaseVerify) await new Promise(resolve => { releaseVerify.resolve = resolve })
                return { status: 200, data: { sessionToken: token, user, expiresAt: '2026-12-07T00:00:00Z' } }
            }
            if (path === '/v1/me' && failMe) return { status: 401, data: { error: { code: 'UNAUTHORIZED', message: '会话已失效' } } }
            if (path === '/v1/cookie-vaults/hoyolab/2') return { status: 200, data: { vault: { platform: 'hoyolab', accountUid: '2' } } }
            return { status: 200, data: { ok: true, user } }
        } },
    }
    globalThis.__cloudMobileMock = mock
    const source = fs.readFileSync(new URL('../src/platform/cloud-mobile.mjs', import.meta.url), 'utf8').replace(/^import .*\r?\n/gm, '')
    const { mobileCloudApi: api } = await import('data:text/javascript;base64,' + Buffer.from(`const { MonaLocal, CapacitorHttp, publicAccount, isPublicDslPath, withDefaultCloudUrl, isRevisionUpload, nonJsonCloudResponse, revisionTooLarge } = globalThis.__cloudMobileMock;\n${source}`).toString('base64'))
    delete globalThis.__cloudMobileMock
    assert.equal((await api('config')).url, 'https://cloud.example.test')
    await api('v1/auth/email/request', 'POST', { email: 'synthetic@example.test' })
    assert.equal(requests.at(-1).url, 'https://cloud.example.test/v1/auth/email/request')
    assert.equal(requests.at(-1).headers['X-Mona-Update-Version'], '8.0.10.2')
    assert.equal(requests.at(-1).headers['X-Mona-Platform'], 'android')
    assert.equal(vault, '{}')
    await assert.rejects(api('config', 'PUT', { url: 'http://remote.example.test' }), /HTTPS/)
    await api('config', 'PUT', { url: 'https://one.example.test' })
    const login = await api('v1/auth/email/verify', 'POST', { challengeId: 'test', code: '123456' })
    assert.deepEqual(login.user, user); assert.equal(login.sessionToken, undefined)
    assert.equal(JSON.parse(vault).sessionToken, token)
    assert.equal((await api('config')).sessionToken, undefined)
    const local = await api('local-accounts')
    assert.equal(local.accounts.length, 2); assert.ok(local.accounts.every(account => !('cookie' in account)))
    // 明文 Cookie 只交给页面加密，不发往在线服务
    const sent = requests.length
    assert.deepEqual(await api('local-accounts/cookie', 'POST', { id: 'hoyolab:2' }), { platform: 'hoyolab', accountUid: '2', cookie: 'synthetic-os-cookie' })
    assert.equal(requests.length, sent)
    const derived = { key: 'synthetic-key', salt: 'synthetic-salt', kdf: { name: 'PBKDF2', hash: 'SHA-256', iterations: 600000 } }
    assert.deepEqual(await api('cookie-key'), { cookieKey: null })
    await api('cookie-key', 'PUT', { ...derived, passphrase: 'never-stored' })
    assert.deepEqual(JSON.parse(vault).cookieKey, { userId: user.id, ...derived })
    assert.deepEqual(await api('cookie-key'), { cookieKey: derived })
    assert.equal(requests.length, sent)
    await api('v1/cookie-vaults/hoyolab/2', 'PUT', { ciphertext: 'sealed', salt: derived.salt, kdf: derived.kdf, version: 1 })
    assert.equal(requests.at(-1).data.ciphertext, 'sealed'); assert.equal(requests.at(-1).headers.Authorization, `Bearer ${token}`)
    assert.equal(originalGameVault, (await mock.MonaLocal.readVault()).text)
    const beforeUpload = vault
    for (const status of [413, 502, 200, 401]) {
        revisionResponse = { status, data: '<html><head>gateway</head></html>' }
        await assert.rejects(api('v1/profiles/fixture/revisions', 'PUT', {}), {
            status: status === 413 ? 413 : 502,
            message: status === 413 ? '云档案过大，请减少同步内容后重试。' : `在线服务返回了非 JSON 内容（HTTP ${status}）`,
        })
        assert.equal(vault, beforeUpload)
    }
    revisionResponse = { status: 413, data: { error: { code: 'BODY_TOO_LARGE', message: '请求内容过大' } } }
    await assert.rejects(api('v1/profiles/fixture/revisions', 'PUT', {}), { code: 'BODY_TOO_LARGE', message: '云档案过大，请减少同步内容后重试。' })
    assert.equal(vault, beforeUpload)
    await api(`v1/sessions/${token.split('.')[0]}`, 'DELETE')
    assert.deepEqual(JSON.parse(vault), { url: 'https://one.example.test' })
    await api('v1/auth/email/verify', 'POST', { challengeId: 'test', code: '123456' })
    failMe = true
    await assert.rejects(api('v1/me'), error => error.status === 401 && error.message === '会话已失效')
    assert.equal((await api('config')).user, null)
    failMe = false; releaseVerify = {}
    const pending = api('v1/auth/email/verify', 'POST', { challengeId: 'test', code: '123456' })
    const change = api('config', 'PUT', { url: 'https://two.example.test' })
    while (!releaseVerify.resolve) await new Promise(resolve => setImmediate(resolve))
    releaseVerify.resolve(); await pending; await change
    assert.deepEqual(JSON.parse(vault), { url: 'https://two.example.test' })
    await api('v1/auth/email/request', 'POST', { email: 'synthetic@example.test' })
    assert.equal(requests.at(-1).headers.Authorization, undefined)
    assert.equal(new URL(requests.at(-1).url).origin, 'https://two.example.test')
})
