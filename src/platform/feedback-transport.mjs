// Senders for a feedback submission. Each resolves {id} and throws with the reason otherwise.
import { feedbackTarget } from '../../server/feedback-forward.mjs'

function result(status, data) {
    if (status === 201) return { id: data.id }
    const error = data?.error
    throw new Error((typeof error === 'object' ? error?.message : error) || `HTTP ${status}`)
}

// Desktop: through the local server (`server/feedback-forward.mjs`), so the page needs no CORS access.
export function desktopFeedbackSender(endpoint, base = '') {
    return async body => {
        const response = await fetch(`${base}/api/feedback`, { method: 'POST', cache: 'no-store',
            headers: { 'X-Mona-Local': '1', 'Content-Type': 'application/json', 'X-Mona-Feedback-Url': encodeURIComponent(endpoint) },
            body: JSON.stringify(body) })
        return result(response.status, await response.json().catch(() => ({})))
    }
}

// Android: a native request (CapacitorHttp.request, passed in) straight to online-service.
export function nativeFeedbackSender(endpoint, request) {
    return async body => {
        const response = await request({ url: feedbackTarget(endpoint).href, method: 'POST', headers: { 'Content-Type': 'application/json' }, data: body,
            responseType: 'json', connectTimeout: 15000, readTimeout: 120000, disableRedirects: true })
        let data = response.data
        if (typeof data === 'string') {
            try { data = JSON.parse(data) } catch { data = { error: { message: `在线服务返回了非 JSON 内容（HTTP ${response.status}）` } } }
        }
        return result(response.status, data)
    }
}
