// Forwards a feedback submission from the desktop page to online-service, only to the feedback path.
// No online account session or credential is used.
import { onlineServiceTarget } from './online-service-target.mjs'

export const feedbackTarget = endpoint => onlineServiceTarget(endpoint, 'v1/feedback', '反馈')

// Attachments make the request large, so it gets longer than the other forwards.
export async function forwardFeedback(endpoint, body, fetchImpl = globalThis.fetch) {
    const target = feedbackTarget(endpoint)
    const response = await fetchImpl(target, { method: 'POST', redirect: 'error', signal: AbortSignal.timeout(120000),
        headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })
    const text = await response.text()
    let data
    try { data = JSON.parse(text) } catch { data = { error: { message: `在线服务返回了非 JSON 内容（HTTP ${response.status}）` } } }
    return { status: response.status, data }
}
