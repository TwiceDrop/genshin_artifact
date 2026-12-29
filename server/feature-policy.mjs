// 分发管理、在线接口和离线客户端共用同一组功能和更新号边界。
export const features = [
    ['search', '单人配装'], ['team_result', '四人轴计算'], ['joint', '四人配装'],
    ['dynamic_score', '动态评分'], ['miyoushe', '米游社导入'], ['hoyolab', 'HoYoLAB 导入'],
    ['online-dsl', '在线手法'], ['online-axis', '在线四人轴'], ['sync', '云同步'], ['share', '分享'],
].map(([id, name]) => ({id, name}))
export const disabledMessage = '该功能暂时不可用，请稍后再试。'

export function validVersion(value) {
    return typeof value === 'string' && /^\d+\.\d+\.\d+\.\d+$/.test(value)
        && value.split('.').map(Number).every(Number.isSafeInteger)
}

export function compareUpdateVersions(a, b) {
    const left = a.split('.').map(Number), right = b.split('.').map(Number)
    const i = left.findIndex((part, index) => part !== right[index])
    return i === -1 ? 0 : left[i] - right[i]
}

export function validPolicy(policy) {
    if (!Number.isSafeInteger(policy?.revision) || policy.revision < 1 || !Array.isArray(policy.rules)
        || Object.keys(policy).length !== 2) return false
    const seen = new Set()
    for (const rule of policy.rules) {
        if (!rule || Object.keys(rule).length !== 4 || !features.some(item => item.id === rule.feature)
            || !['windows', 'android'].includes(rule.platform)) return false
        const {feature, platform, min, max} = rule
        const key = feature + '/' + platform
        if (seen.has(key) || (min !== null && !validVersion(min)) || (max !== null && !validVersion(max))
            || (min && max && compareUpdateVersions(min, max) > 0)) return false
        seen.add(key)
    }
    return true
}

export function isDisabled(rules, feature, platform, version) {
    return rules.some(rule => rule.feature === feature && rule.platform === platform
        && (!rule.min || compareUpdateVersions(version, rule.min) >= 0)
        && (!rule.max || compareUpdateVersions(version, rule.max) <= 0))
}

export function onlineFeature(path) {
    const group = /^\/?v1\/([^/?#]+)/.exec(path)?.[1]
    switch (group) {
        case 'dsl-catalog': return 'online-dsl'
        case 'axis-catalog': return 'online-axis'
        case 'profiles': case 'cookie-vaults': return 'sync'
        case 'shares': case 'dsl-shares': return 'share'
    }
}
