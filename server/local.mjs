import http from 'node:http'
import { createEnkaReader } from './enka.mjs'
import { randomBytes } from 'node:crypto'
import { readFile, stat } from 'node:fs/promises'
import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { LocalUpdater } from './updates.mjs'
import { legacyWindowsInstaller } from './update-sources.mjs'
import { createAuthPatchChannel } from './auth-patch-channel.mjs'
import { PatchStore } from './patch-store.mjs'
import { PatchUpdater } from './patch-updater.mjs'
import { CloudGateway } from './cloud.mjs'
import { isRevisionUpload, revisionTooLarge } from './cloud-response.mjs'
import { forwardUsageStats } from './usage-stats-forward.mjs'
import { forwardFeedback } from './feedback-forward.mjs'
import { FEEDBACK_LIMITS } from './feedback-rules.mjs'
import { communityClient } from './hoyolab.mjs'
import { communityAccount } from './cookie.mjs'
import { startHoyolabWebLogin } from './hoyolab-web-login.mjs'
import { CredentialStore, normalizeCookie, publicAccount } from './credentials.mjs'

export function createLocalServer(options) {
    const server = http.createServer()
    server.on('request', createLocalRequestHandler(server, options))
    return server
}

// The web bundle is also used by the desktop launcher, which has no Vue build environment.
function isStreamerBundle(root) {
    const index = path.join(root, 'index.html')
    return existsSync(index) && readFileSync(index, 'utf8').includes('name="mona-streamer-edition"')
}

export function createLocalRequestHandler(server, { clientFactory = communityClient, webLoginFactory = startHoyolabWebLogin, root = fileURLToPath(new URL('../dist/', import.meta.url)),
    streamerEdition = isStreamerBundle(root),
    cloudGateway, allowMiyousheQr = true, devAuthPatch, updater = new LocalUpdater(),
    patchStore = new PatchStore({ directory: path.join(process.env.MONA_DATA_DIR || fileURLToPath(new URL('../.local-data/', import.meta.url)), 'patches') }),
    patchUpdater = new PatchUpdater({ store: patchStore }),
    credentialStore = new CredentialStore(process.env.MONA_DATA_DIR ? path.join(process.env.MONA_DATA_DIR, 'miyoushe.dpapi') : fileURLToPath(new URL('../.local-data/miyoushe.dpapi', import.meta.url))) } = {}) {
    const readEnka = createEnkaReader()
    const authChannel = devAuthPatch && createAuthPatchChannel({...devAuthPatch, directory: path.join(path.dirname(patchStore.directory), 'auth-patches')})
    let cloud = cloudGateway
    let patchesActivated
    const sessions = new Map()
    const calculationSession = randomBytes(16).toString('hex')
    const cleanup = s => { s.cancelled = true; s.webLogin?.cancel(); s.client.clear() }
    const timer = setInterval(() => { for (const [id, s] of sessions) if (Date.now() > s.expires) { cleanup(s); sessions.delete(id) } }, 60000).unref()
    server.on('close', () => { clearInterval(timer); for (const s of sessions.values()) cleanup(s); sessions.clear() })
    return async (req, res) => {
        const json = (value, status = 200) => { res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' }); res.end(JSON.stringify(value)) }
        const port = server.address().port
        if (![`127.0.0.1:${port}`, `localhost:${port}`].includes(req.headers.host)) return json({ error: '仅允许本机访问' }, 403)
        let url
        try { url = new URL(req.url, `http://${req.headers.host}`) } catch { return json({ error: '地址无效' }, 400) }
        if (url.pathname.startsWith('/api/')) {
            if (req.headers['x-mona-local'] !== '1' || (req.headers.origin && req.headers.origin !== `http://${req.headers.host}`)) return json({ error: '请求来源无效' }, 403)
            if (url.pathname === '/api/calculation/session' && req.method === 'GET') return json({id:calculationSession})
            if (streamerEdition) return json({error: 'Not found'}, 404)
            const sid = req.headers.cookie?.split(';').map(x => x.trim()).find(x => x.startsWith('mona_mys='))?.slice(9)
            let session = sessions.get(sid)
            if (session && Date.now() > session.expires) { cleanup(session); sessions.delete(sid); session = null }
            const revisionUpload = url.pathname.startsWith('/api/cloud/') && isRevisionUpload(url.pathname.slice('/api/cloud'.length), req.method)
            const input = async (limit = 20000) => {
                const chunks = []; let size = 0
                for await (const chunk of req.iterator({ destroyOnReturn: false })) {
                    size += chunk.length
                    if (size > limit) {
                        req.resume()
                        throw Object.assign(new Error('请求过大'), { code: 'BODY_TOO_LARGE' })
                    }
                    chunks.push(chunk)
                }
                return JSON.parse(Buffer.concat(chunks).toString('utf8') || '{}')
            }
            const activate = (client, accountId = null) => {
                if (session) { cleanup(session); sessions.delete(sid) }
                const id = randomBytes(32).toString('hex')
                session = { client, accountId, expires: Date.now() + 30 * 60000, busy: false, cancelled: false }
                sessions.set(id, session)
                res.setHeader('Set-Cookie', `mona_mys=${id}; HttpOnly; SameSite=Strict; Path=/api/mys; Max-Age=1800`)
            }
            const invalidate = (accountId, except) => {
                for (const [id, s] of sessions) if (s !== except && s.accountId === accountId) { cleanup(s); sessions.delete(id) }
            }
            const persistLogin = async s => {
                if (s.cancelled) throw new Error('登录已取消')
                const c = s.client, account = communityAccount(c.cookie, c.platform), { id } = account
                await credentialStore.upsert({ ...account, device: c.device, deviceSeed: c.deviceSeed, deviceFp: c.deviceFp,
                    roles: c.roles, status: 'saved', lastError: '', lastUsedAt: new Date().toISOString() })
                s.accountId = id
                invalidate(id, s)
            }
            const persistState = async s => {
                if (s.accountId && !s.cancelled) await credentialStore.update(s.accountId, {
                    roles: s.client.roles, deviceFp: s.client.deviceFp, lastUsedAt: new Date().toISOString(), status: 'ready', lastError: '',
                })
            }
            try {
                if (url.pathname.startsWith('/api/enka/') && req.method === 'GET') {
                    return json(await readEnka(url.pathname.slice('/api/enka/'.length)))
                }
                if (url.pathname === '/api/usage-stats' && req.method === 'POST') {
                    const result = await forwardUsageStats(decodeURIComponent(req.headers['x-mona-usage-stats-url'] || ''), await input(70000))
                    return json(result.data, result.status)
                }
                if (url.pathname === '/api/feedback' && req.method === 'POST') {
                    const result = await forwardFeedback(decodeURIComponent(req.headers['x-mona-feedback-url'] || ''), await input(FEEDBACK_LIMITS.bodyBytes))
                    return json(result.data, result.status)
                }
                if (url.pathname.startsWith('/api/cloud/')) {
                    cloud ||= new CloudGateway({ file: path.join(path.dirname(credentialStore.file), 'cloud-session.dpapi'), credentialStore })
                    const expectedContext = req.headers['x-mona-cloud-url'] || req.headers['x-mona-cloud-user']
                        ? { url: decodeURIComponent(req.headers['x-mona-cloud-url'] || ''), userId: req.headers['x-mona-cloud-user'] } : undefined
                    const limit = revisionUpload ? 64 * 1024 * 1024
                        : url.pathname.startsWith('/api/cloud/v1/profiles') ? 17 * 1024 * 1024
                        : (url.pathname === '/api/cloud/v1/cookie-vaults' || url.pathname.startsWith('/api/cloud/v1/shares')) ? 524288 : 20000
                    const result = await cloud.handle(url.pathname.slice('/api/cloud'.length) + url.search, req.method,
                        ['GET', 'HEAD'].includes(req.method) ? {} : await input(limit),
                        expectedContext, req.headers['x-mona-update-version'])
                    return json(result.data, result.status)
                }
                // 内容补丁：本机服务启动后第一次被问到时把待生效的补丁换成当前补丁，之后这次运行里不再变化
                if (url.pathname === '/api/patch/overlay' && req.method === 'GET') {
                    patchesActivated ||= patchStore.activatePending()
                    await patchesActivated
                    return json(await patchStore.load(url.searchParams.get('version') || ''))
                }
                // 内容补丁的当前状态（不含补丁数据）：正在生效的、待下次启动生效的、最近一次检查的结果
                if (url.pathname === '/api/patch/info' && req.method === 'GET') {
                    patchesActivated ||= patchStore.activatePending()
                    await patchesActivated
                    const { overlay, ...current } = await patchStore.load(url.searchParams.get('version') || '')
                    return json({ current, pending: await patchStore.pendingPatch(), lastCheck: patchUpdater.status(), auth: await authChannel?.info() })
                }
                // 内容补丁的检查与下载：页面带上自己的版本、补丁地址和公钥；结果不抛错，失败原因在返回值里
                if (url.pathname === '/api/patch/check' && req.method === 'POST') {
                    const body = await input()
                    const [data, auth] = await Promise.all([patchUpdater.check(body), authChannel?.check()])
                    if (!auth) return json(data)
                    const primary = data.status === 'failed' || !['failed', 'installed'].includes(auth.status) ? data : auth
                    return json({...primary, data, auth})
                }
                if (url.pathname === '/api/patch/status' && req.method === 'GET') return json(patchUpdater.status())
                if (url.pathname.startsWith('/api/update/')) {
                    const legacyInstaller = updater.kind === 'installer'
                    if (url.pathname === '/api/update/info' && req.method === 'GET') {
                        const info = updater.info()
                        return json(legacyInstaller ? {...info, canInstall: false} : info)
                    }
                    if (url.pathname === '/api/update/status' && req.method === 'GET') return json(updater.status())
                    const body = await input()
                    if (req.method !== 'POST') return json({error: '方法无效'}, 405)
                    if (url.pathname === '/api/update/latest') {
                        const release = await updater.latest(body.accelerated, body.currentVersion)
                        return json({...release, assets: release.assets.filter(asset => !legacyWindowsInstaller.test(asset.name))})
                    }
                    if (legacyInstaller && ['/api/update/probe', '/api/update/download', '/api/update/install'].includes(url.pathname)) {
                        return json({error: '网页版不支持安装包更新'}, 403)
                    }
                    if (url.pathname === '/api/update/probe') return json(await updater.probe(body.version, body.source))
                    if (url.pathname === '/api/update/download') return json(await updater.start(body.version, body.source))
                    if (url.pathname === '/api/update/cancel') return json(await updater.cancel())
                    if (url.pathname === '/api/update/install') {
                        const status = await updater.install(port)
                        if (res.destroyed && updater.kind === 'tauri') updater.notify()
                        else res.once(updater.kind === 'tauri' ? 'close' : 'finish', () => updater.notify())
                        return json(status)
                    }
                    return json({error: '接口不存在'}, 404)
                }
                if (url.pathname === '/api/mys/accounts' && req.method === 'GET') {
                    const accounts = (await credentialStore.all()).map(publicAccount).sort((a, b) => (b.lastUsedAt || '').localeCompare(a.lastUsedAt || ''))
                    return json({ accounts, activeId: session?.accountId || null })
                }
                if (url.pathname === '/api/mys/accounts' && req.method === 'POST') {
                    if (session?.busy) return json({ error: '同步中，请先取消' }, 409)
                    const body = await input()
                    const programs = body.source === 'cloud-vault' && body.platform === 'miyoushe' ? await authChannel?.programs() : null
                    const normalized = communityAccount(body.cookie, body.platform, programs?.cloudImport), client = clientFactory(normalized.platform)
                    client.cookie = normalized.cookie
                    // Validate ownership before accepting a manually supplied Cookie.
                    await client.getRoles()
                    activate(client, normalized.id)
                    await persistLogin(session)
                    return json({ account: publicAccount(await credentialStore.get(normalized.id)) })
                }
                if (url.pathname === '/api/mys/select' && req.method === 'POST') {
                    if (session?.busy) return json({ error: '同步中，请先取消' }, 409)
                    const saved = await credentialStore.get(String((await input()).id))
                    if (!saved) return json({ error: '已保存账号不存在，请添加账号' }, 404)
                    const client = clientFactory(saved.platform)
                    for (const key of ['cookie', 'device', 'deviceSeed', 'deviceFp', 'roles']) if (saved[key] !== undefined) client[key] = saved[key]
                    activate(client, saved.id)
                    await credentialStore.update(saved.id, { lastUsedAt: new Date().toISOString() })
                    return json({ account: publicAccount(saved), roles: client.roles })
                }
                if (url.pathname.startsWith('/api/mys/accounts/') && req.method === 'DELETE') {
                    const id = decodeURIComponent(url.pathname.slice('/api/mys/accounts/'.length))
                    await credentialStore.remove(id)
                    invalidate(id)
                    return json({ ok: true })
                }
                if (url.pathname === '/api/mys/login' && req.method === 'POST') {
                    if (session?.busy) return json({ error: '同步中，请先取消' }, 409)
                    const { platform = 'miyoushe' } = await input()
                    if (platform === 'miyoushe' && !allowMiyousheQr) return json({ error: '该登录方式暂时关闭，请尝试通过其他方式登录。' }, 403)
                    const client = clientFactory(platform)
                    if (platform === 'hoyolab') {
                        activate(client)
                        const current = session
                        current.webLogin = webLoginFactory(path.join(path.dirname(credentialStore.file), 'hoyolab-webview'))
                        current.webLogin.promise.then(cookie => {
                            if (!current.cancelled) client.cookie = normalizeCookie(cookie).cookie
                        }).catch(error => { if (!current.cancelled) current.loginError = error })
                        return json({ mode: 'web' })
                    }
                    if (authChannel) client.exchangeProgram = (await authChannel.programs()).qrExchange
                    const qr = await client.createQR()
                    activate(client)
                    return json(qr)
                }
                if (!session) return json({ error: '本地连接已结束，请重新选择已保存账号，无需重新扫码' }, 401)
                const c = session.client
                if (url.pathname === '/api/mys/logout' && req.method === 'POST') {
                    cleanup(session); sessions.delete(sid)
                    res.setHeader('Set-Cookie', 'mona_mys=; HttpOnly; SameSite=Strict; Path=/api/mys; Max-Age=0')
                    return json({ ok: true })
                }
                if (url.pathname === '/api/mys/cancel' && req.method === 'POST') { session.cancelled = true; session.webLogin?.cancel(); c.cancelVerification(); return json({ ok: true }) }
                if (url.pathname === '/api/mys/verification/cancel' && req.method === 'POST') {
                    c.cancelVerification(); return json({ ok: true })
                }
                if (['/api/mys/verification/start', '/api/mys/verification/complete'].includes(url.pathname) && req.method === 'POST') {
                    if (session.busy) return json({ error: '已有请求正在进行' }, 409)
                    session.busy = true; session.cancelled = false
                    try {
                        const result = url.pathname.endsWith('/start') ? await c.startVerification() : await c.completeVerification(await input())
                        if (session.cancelled) throw new Error('验证已取消')
                        return json(result)
                    } finally { session.busy = false }
                }
                if (url.pathname === '/api/mys/poll' && req.method === 'POST') {
                    if (session.cancelled) throw new Error('登录已取消')
                    if (session.loginError) throw session.loginError
                    const state = session.webLogin ? { status: c.cookie ? 'Confirmed' : 'Waiting' } : await c.pollQR()
                    if (state.status === 'Confirmed' && !session.accountId) await persistLogin(session)
                    return json(state)
                }
                if (url.pathname === '/api/mys/roles' && req.method === 'GET') {
                    const roles = await c.getRoles(); await persistState(session); return json(roles)
                }
                if (url.pathname === '/api/mys/progress' && req.method === 'GET') return json(session.progress || { completed: 0, total: 0 })
                if (url.pathname === '/api/mys/import' && req.method === 'POST') {
                    if (session.busy) return json({ error: '已有同步正在进行' }, 409)
                    const { uid } = await input()
                    session.busy = true; session.cancelled = false; session.expires = Date.now() + 30 * 60000; session.progress = { completed: 0, total: 0 }
                    try {
                        const snapshot = await c.snapshot(String(uid), p => { session.progress = p }, () => session.cancelled)
                        if (session.cancelled) throw new Error('同步已取消')
                        await persistState(session)
                        return json(snapshot)
                    } finally { session.busy = false }
                }
                return json({ error: '接口不存在' }, 404)
            } catch (e) {
                if (revisionUpload && e.code === 'BODY_TOO_LARGE') {
                    const failure = revisionTooLarge()
                    return json(failure.data, failure.status)
                }
                if (session?.accountId && !session.cancelled && Number.isFinite(e.retcode)) {
                    await credentialStore.update(session.accountId, { status: [-100, 10001, 10002].includes(e.retcode) ? 'expired' : 'error', lastError: e.message }).catch(() => {})
                }
                return json({ error: e instanceof SyntaxError ? '请求格式无效' : e.message, ...(Number.isFinite(e.retcode) ? { retcode: e.retcode } : {}) }, 502)
            }
        }
        if (!['GET', 'HEAD'].includes(req.method)) return json({ error: '方法无效' }, 405)
        try {
            const file = path.resolve(root, '.' + decodeURIComponent(url.pathname === '/' ? '/index.html' : url.pathname))
            if (!file.startsWith(path.resolve(root) + path.sep)) return json({ error: '路径无效' }, 403)
            if (!(await stat(file)).isFile()) throw new Error()
            const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.webp': 'image/webp', '.jpg': 'image/jpeg', '.ico': 'image/x-icon', '.woff2': 'font/woff2' }
            let body
            if (req.method !== 'HEAD') {
                body = await readFile(file)
                if (file === path.resolve(root, 'index.html')) {
                    body = body.toString('utf8').replace('</head>', '<meta name="mona-local-program" content="true"></head>')
                }
            }
            res.writeHead(200, { 'Content-Type': types[path.extname(file)] || 'application/octet-stream', 'Cache-Control': 'no-cache', 'X-Content-Type-Options': 'nosniff' })
            res.end(body)
        } catch { res.writeHead(404); res.end('Not found. Run npm run build:local first.') }
    }
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const port = Number(process.env.MONA_PORT || 4183)
    createLocalServer().listen(port, '127.0.0.1', () => console.log(`霜月工坊本地版：http://127.0.0.1:${port}/#/`))
}
