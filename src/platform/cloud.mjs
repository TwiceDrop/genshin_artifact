import { isNative } from './native.mjs'
import { isPublicDslPath } from '../../server/cloud-config.mjs'
import { accountProtection } from '../store/account-protection.mjs'
import { onlineFeature } from '../../server/feature-policy.mjs'
import { requireFeature } from './feature-control.mjs'

async function request(path, method = 'GET', body, expectedContext) {
    if (isNative) return (await import('./cloud-mobile.mjs')).mobileCloudApi(path, method, body, expectedContext)
    const response = await fetch(`/api/cloud/${path}`, {
        method, credentials: 'same-origin', cache: 'no-store',
        headers: {
            'X-Mona-Local': '1', 'X-Mona-Update-Version': process.env.MONA_UPDATE_VERSION,
            ...(expectedContext ? { 'X-Mona-Cloud-Url': encodeURIComponent(expectedContext.url), ...(expectedContext.userId ? { 'X-Mona-Cloud-User': expectedContext.userId } : {}) } : {}),
            ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
        },
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    })
    if (!response.headers.get('content-type')?.includes('application/json')) throw new Error('在线账号需要本机服务，请从桌面启动器打开')
    const data = await response.json()
    if (!response.ok) throw Object.assign(new Error(data.error?.message || data.error || `在线服务 HTTP ${response.status}`), { ...(typeof data.error === 'object' ? data.error : {}), status: response.status, retryAfterSeconds: data.error?.retryAfterSeconds || data.retryAfterSeconds })
    return data
}

// 成功后会改变登录状态的接口：登录、注册、重设密码（服务端注销全部会话）、退出登录；注销账号（DELETE v1/me）另在下面判断
const CONTEXT_PATHS = ['v1/auth/email/verify', 'v1/auth/register', 'v1/auth/password/login', 'v1/auth/password/reset', 'v1/auth/logout']
const contextRevisionKey = 'mona-cloud-context-revision'

export function cloudContextRevision() {
    return globalThis.window?.localStorage?.getItem(contextRevisionKey)
}

function notifyContextChange() {
    if (typeof window === 'undefined') return
    try {
        window.localStorage?.setItem(contextRevisionKey, crypto.randomUUID())
    } catch (error) {
        console.error('无法记录在线服务配置变更', error)
    }
    window.dispatchEvent(new Event('mona-cloud-context-change'))
}

export async function cloudApi(path, method = 'GET', body, expectedContext) {
    accountProtection.assertWritable()
    requireFeature(onlineFeature(path))
    try {
        const result = await request(path, method, body, expectedContext)
        if ((path === 'config' && method === 'PUT') || CONTEXT_PATHS.includes(path) || (path === 'v1/me' && method === 'DELETE') || (path.startsWith('v1/sessions/') && method === 'DELETE')) notifyContextChange()
        return result
    } catch (error) {
        if (error.status === 401 ? !isPublicDslPath(path) : error.code === 'CLOUD_CONTEXT_CHANGED') notifyContextChange()
        throw error
    }
}
