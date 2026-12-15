// The one list of usage stats feature IDs. The client decides what it may report from it,
// online-service validates uploads against it, and the stats page shows its names.
// IDs are stored server side and kept across versions: rename a name freely, never an ID.
// A page feature is recorded by the global route hook; an action feature is recorded where the action succeeds.
// No Vue, browser or Node-only API here: the browser, the Node tests and online-service all import this file.

const PAGES = [
    ['page.calculate', '配装计算', '/calculate'],
    ['page.artifacts', '圣遗物仓库', '/artifacts'],
    ['page.artifacts-kumi', '圣遗物组', '/artifacts-kumi'],
    ['page.team-optimization', '四人轴', '/team-optimization'],
    ['page.account', '账号', '/account'],
    ['page.uid-data', 'UID 数据', '/uid-data'],
    ['page.calculation-history', '历史记录', '/calculation-history'],
    ['page.dsl-management', 'kuutar_dsl 管理', '/dsl-management'],
    ['page.export-tools-help', '导出工具帮助', '/help/export-tools'],
    ['page.copyright', '版权与免责声明', '/copyright'],
    ['page.setup', '设置', '/setup'],
    ['page.intro', '介绍页', '/intro'],
    ['page.login', '登录', '/login'],
    ['page.online-account', '账户管理与同步', '/online-account'],
    ['page.feedback', '反馈', '/feedback'],
]

// The server still accepts queued uploads from clients that had these pages.
const LEGACY_PAGES = [
    ['page.presets', '角色预设'],
    ['page.playground', 'Playground'],
]

const ACTIONS = [
    ['action.single-optimize', '单人配装', {characters: true}],
    ['action.dynamic-artifact-score', '动态圣遗物评分'],
    ['action.team-dps', '四人轴计算', {characters: true}],
    ['action.miyoushe-import', '米游社/HoYoLAB 导入'],
    ['action.artifact-file-import', '导入圣遗物文件'],
    ['action.uid-data-restore', '还原 UID 数据'],
    ['action.data-export', '导出数据'],
    ['action.preset-save', '保存预设'],
    ['action.kumi-save', '保存圣遗物组'],
    ['action.clear-selected', '清空已选'],
    ['action.color-mode-change', '切换外观'],
    ['action.locale-change', '切换语言'],
    ['action.update-check', '检查更新'],
    ['action.update-install', '安装更新'],
    ['action.debug-export', 'Debug 导出'],
    ['action.feedback-submit', '提交反馈'],
]

// The platforms an upload may name. The desktop build reports windows and the Android build android.
export const USAGE_PLATFORMS = Object.freeze(['windows', 'android'])

// Upload rules shared by the client queue and the online-service check.
// A record's day may be up to `pastDays` before and `futureDays` after the server's UTC day
// (30 days back so an offline client can catch up, 2 days ahead for time zones; developer, 2026-11-12).
// The client keeps one day less than pastDays, since a player west of UTC is a day behind the server.
export const USAGE_UPLOAD_RULES = Object.freeze({ maxRecords: 500, pastDays: 30, futureDays: 2 })

const FEATURES = Object.freeze([
    ...PAGES.map(([id, name, route]) => Object.freeze({id, category: 'page', name, route})),
    ...LEGACY_PAGES.map(([id, name]) => Object.freeze({id, category: 'page', name})),
    // `characters`: records of this action may also name the characters it ran for (server/usage-stats-characters.mjs).
    ...ACTIONS.map(([id, name, options]) => Object.freeze({id, category: 'action', name, ...options})),
])
const BY_ID = new Map(FEATURES.map(f => [f.id, f]))
const BY_ROUTE = new Map(FEATURES.filter(f => f.route).map(f => [f.route, f.id]))

export function listUsageFeatures() {
    return FEATURES
}

export function getUsageFeature(id) {
    return BY_ID.get(id)
}

// `route` is the path of the matched route record (for an alias, the path of the record it aliases).
export function usageFeatureIdForRoute(route) {
    return BY_ROUTE.get(route)
}
