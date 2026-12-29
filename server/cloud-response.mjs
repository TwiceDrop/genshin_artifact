export function isRevisionUpload(path, method) {
    return method === 'PUT' && /^\/?v1\/profiles\/[^/?]+\/revisions(?:\?|$)/.test(path)
}

export function revisionTooLarge() {
    return { status: 413, data: { error: { code: 'BODY_TOO_LARGE', message: '云档案过大，请减少同步内容后重试。' } } }
}

export function nonJsonCloudResponse(status) {
    if (status === 413) return { status, data: { error: { code: 'BODY_TOO_LARGE', message: '请求内容过大（HTTP 413）' } } }
    // 网关返回的 HTML 无法证明在线会话已失效。
    return { status: status < 400 || status === 401 ? 502 : status,
        data: { error: { message: `在线服务返回了非 JSON 内容（HTTP ${status}）` } } }
}
