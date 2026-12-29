import { disabledMessage, isDisabled, validPolicy } from '../../server/feature-policy.mjs'

const endpoint = 'https://mona.twicedrop.cn/v1/feature-policy'
const storageKey = 'mona.featurePolicy'
let active

export function requireFeature(feature) {
    if (active?.disabled(feature)) {
        throw Object.assign(new Error(disabledMessage), {code:'FEATURE_DISABLED', status:403, feature})
    }
}

// 只记录服务器确认过的完整规则。连接状态、失败响应和单次业务请求的 403 都不改变规则。
export function startFeatureControl({platform, version, host = window, fetchImpl = fetch, log = console.warn}) {
    let policy, pendingSave = false
    const session = {
        disabled: feature => policy && isDisabled(policy.rules, feature, platform, version),
    }
    active = session

    function restore() {
        try {
            const raw = host.localStorage.getItem(storageKey)
            if (raw === null) return
            const saved = JSON.parse(raw)
            if (!validPolicy(saved)) throw new Error('本地功能规则格式错误')
            if (!policy || saved.revision > policy.revision) {
                policy = saved
                pendingSave = false
            }
        } catch (error) { log('读取功能规则失败', error) }
    }

    async function refresh() {
        try {
            const response = await fetchImpl(endpoint, {
                cache:'no-store', credentials:'omit', redirect:'error', signal:AbortSignal.timeout(10000),
            })
            if (response.status !== 200) throw new Error('HTTP ' + response.status)
            const incoming = await response.json()
            if (!validPolicy(incoming)) throw new Error('云端功能规则格式错误')
            if (active !== session) return
            // 多窗口或并发刷新时，过期响应不能覆盖已经生效的解除指令。
            restore()
            if (!policy || incoming.revision > policy.revision) {
                policy = incoming
                pendingSave = true
            }
            if (!pendingSave) return
            try {
                host.localStorage.setItem(storageKey, JSON.stringify(policy))
                pendingSave = false
            }
            catch (error) { log('保存功能规则失败，本次仅在内存生效', error) }
        } catch (error) { log('获取功能规则失败，保留已有规则', error) }
    }

    const onStorage = event => { if (event.key === storageKey) restore() }
    const onVisible = () => { if (!host.document.hidden) void refresh() }
    restore()
    host.addEventListener('online', refresh)
    host.addEventListener('storage', onStorage)
    host.document.addEventListener('visibilitychange', onVisible)
    const timer = setInterval(onVisible, 60000)
    void refresh()
    return {
        refresh,
        stop() {
            clearInterval(timer)
            host.removeEventListener('online', refresh)
            host.removeEventListener('storage', onStorage)
            host.document.removeEventListener('visibilitychange', onVisible)
            if (active === session) active = undefined
        },
    }
}
