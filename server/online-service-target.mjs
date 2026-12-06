// Where the anonymous uploads (usage stats, feedback) may go. The page sends the build-time endpoint; only https,
// or http on this machine for local checks, is accepted, and only the given path under it is reached.
const LOOPBACK = new Set(['127.0.0.1', 'localhost', '[::1]'])

export function onlineServiceTarget(endpoint, path, label) {
    let base
    try { base = new URL(endpoint) } catch { throw Object.assign(new Error(`${label}地址无效`), { status: 400 }) }
    if (base.username || base.password || !(base.protocol === 'https:' || (base.protocol === 'http:' && LOOPBACK.has(base.hostname))))
        throw Object.assign(new Error(`${label}地址必须是 https`), { status: 400 })
    return new URL(path, base.href.endsWith('/') ? base.href : `${base.href}/`)
}
