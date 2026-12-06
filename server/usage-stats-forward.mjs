// Forwards a usage stats upload from the desktop page to online-service.
// The page sends the build-time endpoint; only https, or http on this machine for local checks, is accepted,
// and only the usage stats upload path is reached. No online account session or credential is used.
import { onlineServiceTarget } from './online-service-target.mjs'

export const usageStatsTarget = endpoint => onlineServiceTarget(endpoint, 'v1/usage-stats', '使用统计')

export async function forwardUsageStats(endpoint, body, fetchImpl = globalThis.fetch) {
    const target = usageStatsTarget(endpoint)
    const response = await fetchImpl(target, { method: 'POST', redirect: 'error', signal: AbortSignal.timeout(15000),
        headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })
    const text = await response.text()
    let data
    try { data = JSON.parse(text) } catch { data = { error: { message: `在线服务返回了非 JSON 内容（HTTP ${response.status}）` } } }
    return { status: response.status, data }
}
