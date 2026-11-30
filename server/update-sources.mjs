const names = ['genshin_artifact', 'KuutarLab', 'kuutar-lab', 'kuutar_lab']
const repositories = names.map(name => ({
    github: `/TwiceDrop/${name}/releases`,
    cnb: `/twicedrop/${name}/-/releases`,
}))
const [originalRepository, ...renamedRepositories] = repositories
export const RELEASE_REPOSITORY = 'TwiceDrop/' + names[0]
export const CNB_REPOSITORY = 'twicedrop/' + names[0]
export const RELEASE_API = 'https://api.github.com/repos' + originalRepository.github + '/latest'
export const CNB_RELEASES = 'https://cnb.cool' + originalRepository.cnb
export const CNB_RELEASE_API = CNB_RELEASES + '/latest'
export const UPDATE_SOURCES = [
    {id: 'github', name: 'GitHub', prefix: ''},
    {id: 'cnb', name: 'CNB.cool', prefix: ''},
    {id: 'ghfast', name: 'ghfast.top', prefix: 'https://ghfast.top/'},
    {id: 'ghproxy', name: 'ghproxy.net', prefix: 'https://ghproxy.net/'},
    {id: 'gh-proxy', name: 'gh-proxy.com', prefix: 'https://gh-proxy.com/'},
]
// 版本号：数字段，可跟 EA（或 -EA），EA 后面可再跟补丁段，例如 7.2.05EA.01；其他 -/+ 后缀不参与比较。
// 数字段先比；数字相同时 EA 早于正式版，两个 EA 再比补丁段。
export function compareVersions(left, right) {
    const parts = value => {
        const version = String(value || '').trim().replace(/^(v?\d+\.\d+\.\d+)-hotfix(\d+)$/i, '$1.$2')
        const match = version.match(/^v?(\d+(?:\.\d+)*)(?:(-?EA)(?:\.(\d+(?:\.\d+)*))?|[-+].*)?$/i)
        return match ? {numbers: match[1].split('.').map(Number), early: !!match[2], patch: (match[3] || '').split('.').filter(Boolean).map(Number)} : null
    }
    const order = (x, y) => {
        for (let i = 0; i < Math.max(x.length, y.length); i++) {
            const delta = (x[i] || 0) - (y[i] || 0)
            if (delta) return Math.sign(delta)
        }
        return 0
    }
    const a = parts(left), b = parts(right)
    if (!a || !b) return null
    return order(a.numbers, b.numbers) || (Number(b.early) - Number(a.early)) || order(a.patch, b.patch)
}
export function sourceUrl(value, sourceId) {
    const source = UPDATE_SOURCES.find(item => item.id === sourceId)
    if (!source) throw new Error('下载线路不存在')
    if (sourceId === 'cnb' && value === RELEASE_API) return CNB_RELEASE_API
    const location = releaseLocation(value)
    const assetPath = location?.url.pathname.slice(location.repository[location.source].length)
    const attachment = /^\/download\/[^/]+\/[^/]+$/.test(assetPath)
    if (sourceId === 'cnb') {
        if (!attachment) throw new Error('CNB线路只支持本项目发布附件')
        return 'https://cnb.cool' + location.repository.cnb + assetPath
    }
    const url = attachment && location.source === 'cnb' ? 'https://github.com' + location.repository.github + assetPath : value
    return source.prefix + url
}
function releaseLocation(value) {
    try {
        const url = new URL(String(value || ''))
        const source = url.hostname === 'github.com' ? 'github' : url.hostname === 'cnb.cool' ? 'cnb' : null
        if (!source || url.protocol !== 'https:' || url.username || url.password) return null
        const pathname = url.pathname.toLowerCase()
        const repository = repositories.find(candidate => {
            const base = candidate[source].toLowerCase()
            return pathname.startsWith(base + '/') || (source === 'cnb' && pathname === base)
        })
        return repository ? {url, source, repository} : null
    } catch { return null }
}
export function officialReleaseUrl(value) {
    return releaseLocation(value)?.url.href ?? null
}
export const legacyWindowsInstaller = /(?:^|_)windows_x64_setup\.exe$/i
export function findReleaseAsset(release, kind) {
    const pattern = {tauri: /(?:^|_)(?:tauri|windows)_x64\.exe$/i, installer: legacyWindowsInstaller, portable: /_web\.zip$/i, android: /_android\.apk$/i, 'android-test': /_mobiletest_android\.apk$/i}[kind]
    return release.assets.find(item => pattern.test(item.name) && (kind !== 'android' || !/_mobiletest_android\.apk$/i.test(item.name)) && officialReleaseUrl(item.browser_download_url))
}
export function releaseAsset(release, kind) {
    const asset = findReleaseAsset(release, kind)
    if (!asset) throw new Error('发布版本缺少对应的更新包（' + kind + '）')
    return asset
}
export async function fetchReleaseMetadata(fetchImpl, _accelerated = false, currentVersion) {
    // Version discovery is independent of the saved download acceleration setting.
    const sources = ['cnb', 'github'].map(id => UPDATE_SOURCES.find(source => source.id === id))
    const errors = []
    let newest
    async function check(source, repository) {
        const endpoint = source.id === 'cnb'
            ? 'https://cnb.cool' + repository.cnb + '/latest'
            : 'https://api.github.com/repos' + repository.github + '/latest'
        const controller = new AbortController()
        const timer = setTimeout(() => controller.abort(), 12000)
        try {
            const response = await fetchImpl(endpoint, {
                headers: {Accept: source.id === 'cnb' ? 'application/json' : 'application/vnd.github+json'}, signal: controller.signal,
            })
            if (!response.ok) throw new Error('HTTP ' + response.status)
            let release = await response.json()
            if (source.id === 'cnb') {
                const location = response.url && releaseLocation(response.url)
                if (response.url && location?.source !== 'cnb') throw new Error('发布版本地址无效')
                const base = 'https://cnb.cool' + (location ? location.repository : repository).cnb
                release = {...release, html_url: base, assets: (release.assets || []).map(asset => ({...asset,
                    browser_download_url: base + '/download/' + encodeURIComponent(release.tag_name) + '/' + encodeURIComponent(asset.name)}))}
            }
            if (!officialReleaseUrl(release.html_url)) throw new Error('发布版本地址无效')
            if (compareVersions(release.tag_name, '0') === null) throw new Error('发布版本号无法识别')
            return release
        } catch (error) { errors.push(source.name + '：' + error.message) }
        finally { clearTimeout(timer) }
    }
    function consider(release) {
        if (release && (!newest || compareVersions(release.tag_name, newest.tag_name) > 0)) newest = release
    }
    for (const source of sources) {
        consider(await check(source, originalRepository))
        if (newest && (!currentVersion || compareVersions(newest.tag_name, currentVersion) > 0)) return newest
    }
    const releases = await Promise.all(renamedRepositories.flatMap(repository => sources.map(source => check(source, repository))))
    releases.forEach(consider)
    if (newest) return newest
    throw new Error('版本查询失败：' + errors.join('；'))
}
