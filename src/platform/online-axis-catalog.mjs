import { isNative } from './native.mjs'
import { requireFeature } from './feature-control.mjs'

const catalogUrl = 'https://mona.twicedrop.cn/v1/axis-catalog'

async function getCatalog(path, signal) {
    requireFeature('online-axis')
    const response = await fetch(catalogUrl + path, {
        method: 'GET', credentials: 'omit', cache: 'no-store', signal,
        headers: { 'X-Mona-Update-Version': process.env.MONA_UPDATE_VERSION, 'X-Mona-Platform': isNative ? 'android' : 'windows' },
    })
    const data = await response.json().catch(() => null)
    if (!response.ok) {
        throw new Error(data?.error?.message || `在线服务 HTTP ${response.status}`)
    }
    return data
}

export async function loadOnlineAxisCatalog(signal) {
    const data = await getCatalog('', signal)
    if (!Array.isArray(data?.entries) || data.entries.some(entry =>
        typeof entry?.id !== 'string' || typeof entry.title !== 'string' || typeof entry.description !== 'string' ||
        !Array.isArray(entry.characters) || entry.characters.length !== 4 || entry.characters.some(id => typeof id !== 'string'))) {
        throw new Error('在线服务响应格式不正确')
    }
    return data
}
export async function loadOnlineAxis(id, signal) {
    const data = await getCatalog(`/${encodeURIComponent(id)}`, signal)
    if (!data?.axis || typeof data.axis !== 'object' || Array.isArray(data.axis)) throw new Error('在线服务响应格式不正确')
    return data
}
