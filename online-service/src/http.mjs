import { createDslCatalog, dslAdminPageFile, DSL_CATALOG_BODY_LIMIT } from './dsl-catalog.mjs'
import { createShares } from './axis-shares.mjs'
import { renderShare, renderShareError, shareAsset, shareHeaders } from './share-page.mjs'
import { createServer } from 'node:http'
import { createLegalDocuments } from './legal-documents.mjs'
import { createCredits } from './credits.mjs'
import { createClientVersionPolicy } from './client-version.mjs'
import { createFeaturePolicy } from './feature-policy.mjs'
import { createAxisCatalog } from './axis-catalog.mjs'
import { ApiError, invalid } from './errors.mjs'
import { createAuth } from './auth.mjs'
import { createCookieVaults, COOKIE_VAULT_BODY_LIMIT, COOKIE_VAULT_BATCH_LIMIT } from './cookie-vaults.mjs'
import { createProfiles, REVISION_BODY_LIMIT, SYNC_BODY_LIMIT } from './profiles.mjs'
import { createFeedback, feedbackPageFile } from './feedback.mjs'
import { FEEDBACK_LIMITS } from '../../server/feedback-rules.mjs'
import { createUsageStats, USAGE_UPLOAD_LIMITS, USAGE_STATS_PAGE_POLICY, usageStatsPageFile } from './usage-stats.mjs'

export function logError(error, event = 'request_error') {
    console.error(JSON.stringify({ event, name: error.name, code: error.code || 'INTERNAL_ERROR', retcode: error.retcode, command: error.command, responseCode: error.responseCode, causeCode: error.cause?.code,
        frames: error.stack?.split('\n').slice(1, 5).map(frame => frame.trim()) }))
}
async function bodyOf(request, maximumBytes = 32768, tooLargeMessage = '请求内容过大') {
    if (!['POST','PATCH','PUT','DELETE'].includes(request.method)) return {}
    const chunks = []
    let size = 0
    for await (const chunk of request.iterator({ destroyOnReturn: false })) {
        size += chunk.length
        if (size > maximumBytes) {
            request.resume()
            throw new ApiError(413, 'BODY_TOO_LARGE', tooLargeMessage)
        }
        chunks.push(chunk)
    }
    if (!size) return {}
    const body = Buffer.concat(chunks).toString('utf8')
    if (!(request.headers['content-type'] || '').toLowerCase().startsWith('application/json')) throw invalid('请求必须使用 JSON')
    try {
        const value = JSON.parse(body)
        if (!value || Array.isArray(value) || typeof value !== 'object') throw new Error()
        return value
    } catch { throw invalid('JSON 格式不正确') }
}
export function createApi(options) {
    const { pool, config, onError = logError } = options
    const auth = createAuth({ ...options, onError }), cookieVaults = createCookieVaults(options), profiles = createProfiles(options)
    const shares = createShares(options)
    const dslCatalog = createDslCatalog(options)
    const usageStats = createUsageStats(options)
    const legalDocuments = createLegalDocuments(pool)
    const credits = createCredits(pool)
    const clientVersion = createClientVersionPolicy(pool)
    const featurePolicy = createFeaturePolicy(pool)
    const axisCatalog = createAxisCatalog(pool)
    const feedback = createFeedback(options)
    return createServer(async (request, response) => {
        const send = (status, value) => {
            if (response.writableEnded) return
            response.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' })
            response.end(JSON.stringify(value))
        }
        try {
            const url = new URL(request.url, 'http://service.local')
            const path = url.pathname
            const method = request.method
            if (method === 'GET' && path === '/v1/feature-policy') {
                response.setHeader('Access-Control-Allow-Origin', '*')
                return send(200, await featurePolicy.read())
            }
            if (method === 'GET' && path === '/v1/credits') {
                response.setHeader('Access-Control-Allow-Origin', '*')
                return send(200, (await credits.read()).content)
            }
            if (method === 'GET' && path === '/v1/legal') {
                response.setHeader('Access-Control-Allow-Origin', '*')
                const { terms, privacy } = await legalDocuments.read()
                return send(200, { terms, privacy })
            }
            const catalogPath = /^\/v1\/dsl-catalog\/([A-Za-z0-9]+)$/.exec(path)
            const adminCatalog = /^\/v1\/admin\/dsl-catalog(?:\/([A-Za-z0-9]+))?$/.exec(path)
            const legalAdminPath = path === '/v1/admin/legal'
            const creditsAdminPath = path === '/v1/admin/credits'
            const versionAdminPath = path === '/v1/admin/client-version'
            const featureAdminPath = path === '/v1/admin/feature-policy'
            const axisAdminPath = /^\/v1\/admin\/axis-catalog(?:\/([^/]+))?$/.exec(path)
            const axisCatalogPath = /^\/v1\/axis-catalog(?:\/([^/]+))?$/.exec(path)
            const axisRead = axisCatalogPath && (method === 'GET' || method === 'OPTIONS')
            if (axisRead) {
                response.setHeader('Access-Control-Allow-Origin', '*')
            }
            const publicRead = method === 'GET' && (path.startsWith('/s/') || path.startsWith('/share-assets/'))
            const origin = request.headers.origin
            const adminFeedback = /^\/v1\/admin\/feedback(?:\/(\d{1,9})(?:\/attachments\/(\d{1,9}))?)?$/.exec(path)
            // Browsers send Origin for the admin pages' same-origin writes and for their module scripts as well.
            const sameOriginAdmin = (((catalogPath || legalAdminPath || creditsAdminPath || versionAdminPath || featureAdminPath) && method === 'PUT')
                || (axisAdminPath && ['POST', 'PUT', 'DELETE'].includes(method))
                || (adminFeedback && ['PATCH', 'DELETE'].includes(method))
                || (method === 'GET' && path.startsWith('/admin/')))
                && (origin === 'https://' + request.headers.host || origin === 'http://' + request.headers.host)
            if (origin && !publicRead && !axisRead && !sameOriginAdmin) {
                if (!config.allowedOrigins.includes(origin)) throw new ApiError(403, 'ORIGIN_NOT_ALLOWED', '此来源不能访问在线服务')
                response.setHeader('Access-Control-Allow-Origin', origin)
                response.setHeader('Vary', 'Origin')
            }
            if (request.method === 'OPTIONS') {
                response.writeHead(204, { 'Access-Control-Allow-Methods': 'GET,POST,PATCH,PUT,DELETE,OPTIONS', 'Access-Control-Allow-Headers': 'Authorization,Content-Type,X-Mona-Update-Version,X-Mona-Platform', 'Access-Control-Max-Age': '600' })
                response.end(); return
            }
            if (method === 'GET' && path === '/healthz') {
                await pool.query('SELECT 1')
                return send(200, { ok: true })
            }
            const ip = config.trustProxy && request.headers['x-forwarded-for']
                ? request.headers['x-forwarded-for'].split(',')[0].trim() : request.socket.remoteAddress || 'unknown'
            if (method === 'POST' && path === '/v1/usage-stats') return send(200, await usageStats.ingest(await bodyOf(request, USAGE_UPLOAD_LIMITS.bodyBytes), ip))
            if (method === 'GET' && path === '/v1/usage-stats/summary') return send(200, await usageStats.summary(url.searchParams, request.headers.authorization))
            if (method === 'POST' && path === '/v1/feedback') {
                const size = Number(request.headers['content-length'] ?? NaN)
                return send(201, await feedback.receive(ip, size, () => bodyOf(request, FEEDBACK_LIMITS.bodyBytes)))
            }
            if (adminFeedback) {
                feedback.authorize(request.headers.authorization)
                const [, id, attachmentId] = adminFeedback
                if (!id && method === 'GET') return send(200, await feedback.list(url.searchParams))
                if (id && !attachmentId && method === 'GET') return send(200, await feedback.detail(id))
                if (id && !attachmentId && method === 'PATCH') return send(200, await feedback.update(id, await bodyOf(request)))
                if (id && !attachmentId && method === 'DELETE') return send(200, await feedback.remove(id))
                if (attachmentId && method === 'GET') {
                    const file = await feedback.attachment(id, attachmentId)
                    const filename = encodeURIComponent(file.name).replace(/['()*]/g, c => '%' + c.charCodeAt(0).toString(16))
                    response.writeHead(200, { 'Content-Type': file.mime, 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff',
                        'Content-Disposition': "attachment; filename*=UTF-8''" + filename })
                    return response.end(file.data)
                }
            }
            if (method === 'GET' && adminCatalog) {
                dslCatalog.authorize(request.headers.authorization)
                return send(200, adminCatalog[1] ? await dslCatalog.read(adminCatalog[1]) : await dslCatalog.list())
            }
            if (creditsAdminPath && (method === 'GET' || method === 'PUT')) {
                dslCatalog.authorize(request.headers.authorization)
                return send(200, method === 'GET' ? await credits.read() : await credits.save(await bodyOf(request, DSL_CATALOG_BODY_LIMIT)))
            }
            if (legalAdminPath && (method === 'GET' || method === 'PUT')) {
                dslCatalog.authorize(request.headers.authorization)
                return send(200, method === 'GET' ? await legalDocuments.read() : await legalDocuments.save(await bodyOf(request, DSL_CATALOG_BODY_LIMIT)))
            }
            if (versionAdminPath && (method === 'GET' || method === 'PUT')) {
                dslCatalog.authorize(request.headers.authorization)
                return send(200, method === 'GET' ? await clientVersion.read() : await clientVersion.save(await bodyOf(request)))
            }
            if (featureAdminPath && (method === 'GET' || method === 'PUT')) {
                dslCatalog.authorize(request.headers.authorization)
                const policy = method === 'GET' ? await featurePolicy.read() : await featurePolicy.save(await bodyOf(request))
                return send(200, { ...policy, features: featurePolicy.features })
            }
            if (axisAdminPath) {
                dslCatalog.authorize(request.headers.authorization)
                const id = axisAdminPath[1]
                if (!id && method === 'GET') return send(200, await axisCatalog.list())
                if (!id && method === 'POST') return send(201, await axisCatalog.publish(await bodyOf(request, DSL_CATALOG_BODY_LIMIT)))
                if (id && method === 'PUT') return send(200, await axisCatalog.update(id, await bodyOf(request, DSL_CATALOG_BODY_LIMIT)))
                if (id && method === 'DELETE') return send(200, await axisCatalog.remove(id, await bodyOf(request)))
                return send(404, { error: { code: 'NOT_FOUND' } })
            }
            if (catalogPath && method === 'PUT') {
                dslCatalog.authorize(request.headers.authorization)
                return send(200, await dslCatalog.publish(catalogPath[1], await bodyOf(request, DSL_CATALOG_BODY_LIMIT)))
            }
            const pageFile = method === 'GET' && path.startsWith('/admin/')
                ? await dslAdminPageFile(path) ?? await usageStatsPageFile(path) ?? await feedbackPageFile(path) : null
            if (pageFile) {
                response.writeHead(200, { 'Content-Type': pageFile.type, 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff',
                    'Content-Security-Policy': pageFile.policy ?? USAGE_STATS_PAGE_POLICY, 'Referrer-Policy': 'no-referrer' })
                return response.end(pageFile.body)
            }
            const asset = /^\/share-assets\/([a-zA-Z0-9.-]+)$/.exec(path)
            if (method === 'GET' && asset) {
                const file = await shareAsset(asset[1])
                if (!file) return send(404, { error: { code: 'NOT_FOUND' } })
                response.writeHead(200, { ...shareHeaders, 'Content-Type': file.type })
                return response.end(file.body)
            }
            const publicLink = /^\/s\/([^/]+)(\/download)?$/.exec(path)
            if (method === 'GET' && publicLink) {
                let published
                try { published = await shares.read(publicLink[1]) }
                catch (error) {
                    if (publicLink[2]) throw error
                    if (!(error instanceof ApiError)) onError(error)
                    response.writeHead(error.status || 500, { ...shareHeaders, 'Content-Type':'text/html; charset=utf-8' })
                    return response.end(renderShareError(error.code))
                }
                if (publicLink[2]) {
                    if (published.kind !== 'axis') throw new ApiError(404, 'NOT_FOUND', '此分享没有轴文件')
                    const filename = encodeURIComponent(published.axis.id.replace(/[^\p{L}\p{N}._-]/gu, '_').slice(0,80)) + '.mona-axis.json'
                    response.setHeader('Content-Disposition', "attachment; filename=axis.mona-axis.json; filename*=UTF-8''" + filename)
                    return send(200, published.axis)
                }
                response.writeHead(200, { ...shareHeaders, 'Content-Type':'text/html; charset=utf-8' })
                return response.end(renderShare(published, publicLink[1]))
            }
            // 客户端接口统一在此检查，包含匿名读取与已登录的请求。旧版仍可退出登录。
            if (path.startsWith('/v1/') && !(method === 'POST' && path === '/v1/auth/logout')) {
                await clientVersion.check(request.headers['x-mona-update-version'])
                await featurePolicy.check(path, request.headers['x-mona-platform'], request.headers['x-mona-update-version'])
            }
            if (axisRead) return send(200, axisCatalogPath[1] ? await axisCatalog.read(axisCatalogPath[1]) : await axisCatalog.list())
            if (method === 'POST' && path === '/v1/auth/email/request') return send(200, await auth.requestCode(await bodyOf(request), ip))
            if (method === 'POST' && path === '/v1/auth/email/verify') return send(200, await auth.verifyCode(await bodyOf(request), ip))
            if (method === 'POST' && path === '/v1/auth/register') return send(200, await auth.register(await bodyOf(request), ip))
            if (method === 'POST' && path === '/v1/auth/password/login') return send(200, await auth.passwordLogin(await bodyOf(request), ip))
            if (method === 'POST' && path === '/v1/auth/password/reset') return send(200, await auth.resetPassword(await bodyOf(request), ip))
            if (method === 'GET' && path === '/v1/dsl-catalog/manifest') return send(200, await dslCatalog.manifest())
            if (method === 'GET' && path === '/v1/dsl-catalog/batch') return send(200, await dslCatalog.batch(url.searchParams.get('ids')))
            if (catalogPath && method === 'GET') return send(200, await dslCatalog.read(catalogPath[1]))
            const dslShare = /^\/v1\/dsl-shares\/([^/]+)$/.exec(path)
            if (method === 'GET' && dslShare) {
                const published = await shares.read(dslShare[1])
                if (published.kind !== 'dsl') throw new ApiError(404, 'SHARE_NOT_FOUND', '此链接没有分享 kuutar_dsl')
                const { title, character, source, description } = published.content
                return send(200, { document: { name:title, character, source, description, generator:null, weapon:null } })
            }
            const identity = await auth.authenticate(request.headers.authorization)
            const userId = identity.user.id
            if (path === '/v1/shares' && method === 'POST') return send(200, await shares.create(userId, await bodyOf(request, 524288)))
            if (path === '/v1/shares' && method === 'GET') return send(200, await shares.list(userId))
            const sharePath = /^\/v1\/shares\/([^/]+)$/.exec(path)
            if (sharePath) {
                if (method === 'GET') return send(200, await shares.info(userId, sharePath[1]))
                if (method === 'PUT') return send(200, await shares.update(userId, sharePath[1], await bodyOf(request, 524288)))
                if (method === 'DELETE') return send(200, await shares.revoke(userId, sharePath[1]))
            }
            if (method === 'GET' && path === '/v1/me') return send(200, { user: identity.user })
            if (method === 'PATCH' && path === '/v1/me') return send(200, await auth.updateMe(identity, await bodyOf(request)))
            if (method === 'POST' && path === '/v1/me/password') return send(200, await auth.changePassword(identity, await bodyOf(request)))
            if (method === 'POST' && path === '/v1/me/email') return send(200, await auth.changeEmail(identity, await bodyOf(request)))
            if (method === 'DELETE' && path === '/v1/me') return send(200, await auth.deleteAccount(identity, await bodyOf(request)))
            if (method === 'POST' && path === '/v1/auth/logout') return send(200, await auth.revoke(identity, identity.sessionId))
            if (method === 'GET' && path === '/v1/sessions') return send(200, await auth.sessions(identity))
            const sessionPath = /^\/v1\/sessions\/([^/]+)$/.exec(path)
            if (sessionPath && method === 'DELETE') return send(200, await auth.revoke(identity, sessionPath[1]))
            if (path === '/v1/cookie-vaults' && method === 'GET') return send(200, await cookieVaults.list(userId))
            if (path === '/v1/cookie-vaults' && method === 'PUT') {
                await auth.limit(`bind-user:${userId}`, 600, 20)
                return send(200, await cookieVaults.replaceAll(userId, await bodyOf(request, COOKIE_VAULT_BATCH_LIMIT)))
            }
            const vaultPath = /^\/v1\/cookie-vaults\/([^/]+)\/([^/]+)$/.exec(path)
            if (vaultPath) {
                const [, platform, accountUid] = vaultPath
                if (method === 'GET') return send(200, await cookieVaults.get(userId, platform, accountUid))
                if (method === 'DELETE') return send(200, await cookieVaults.remove(userId, platform, accountUid))
                if (method === 'PUT') {
                    await auth.limit(`bind-user:${userId}`, 600, 20)
                    return send(200, await cookieVaults.save(userId, platform, accountUid, await bodyOf(request, COOKIE_VAULT_BODY_LIMIT)))
                }
            }
            if (path === '/v1/profiles' && method === 'POST') return send(200, await profiles.create(userId, await bodyOf(request)))
            if (path === '/v1/profiles' && method === 'GET') return send(200, await profiles.list(userId, url.searchParams))
            const profilePath = /^\/v1\/profiles\/([^/]+)(?:\/(revisions|history)(?:\/([^/]+))?)?$/.exec(path)
            if (profilePath) {
                const [, id, collection, item] = profilePath
                if (!collection && method === 'GET') return send(200, await profiles.get(userId, id))
                if (!collection && method === 'DELETE') return send(200, await profiles.remove(userId, id, await bodyOf(request)))
                if (collection === 'revisions' && !item && method === 'PUT') {
                    const input = await bodyOf(request, REVISION_BODY_LIMIT, '云档案过大，请减少同步内容后重试。')
                    return send(200, await profiles.commit(userId, id, input))
                }
                if (collection === 'revisions' && !item && method === 'GET') return send(200, await profiles.revisions(userId, id, url.searchParams))
                if (collection === 'revisions' && item && method === 'GET') return send(200, await profiles.revision(userId, id, item))
                if (collection === 'history' && !item && method === 'POST') return send(200, await profiles.appendHistory(userId, id, await bodyOf(request, SYNC_BODY_LIMIT)))
                if (collection === 'history' && !item && method === 'GET') return send(200, await profiles.history(userId, id, url.searchParams))
                if (collection === 'history' && item && method === 'GET') return send(200, await profiles.historyEntry(userId, id, item))
            }
            throw new ApiError(404, 'NOT_FOUND', '接口不存在')
        } catch (error) {
            if (!(error instanceof ApiError)) onError(error)
            if (error.details?.retryAfterSeconds) response.setHeader('Retry-After', error.details.retryAfterSeconds)
            send(error.status || 500, { error: { code: error.code && error instanceof ApiError ? error.code : 'INTERNAL_ERROR',
                message: error instanceof ApiError ? error.message : '在线服务暂时不可用，请稍后重试', ...(error.details || {}) } })
        }
    })
}
