import { mergeTeamDpsTaskFields, teamDpsTaskFieldsKey } from '../../beta-data/team-dps-library.mjs'
import { backupDomains, profileDomains } from './profile-domains.mjs'
import { historyKey } from '../algorithms/calculation-history.mjs'
import { nextAccountId } from './account-storage.mjs'

const format = 'mona-account-backup'
const object = value => value !== null && typeof value === 'object' && !Array.isArray(value)
const id = value => Number.isSafeInteger(value) && value > 0
const slots = ['flower', 'feather', 'sand', 'cup', 'head']
const accountKey = (type, n) => `mona_account_${type}_${n}`
const stored = raw => typeof raw === 'string' ? JSON.parse(raw) : raw
const unsafeKeys = /^(?:__proto__|prototype|constructor)$/i
const secretFields = /^(?:cookie|cookies|stoken|ltoken|cookie_token|authorization|sessionToken|accessToken|refreshToken|password|secretKey|serviceUrl|cloudUrl)$/i

function checkPlayerFields(node, presetNames) {
    if (!node || typeof node !== 'object') return
    for (const key of Object.keys(node)) {
        // Only the keys of the validated preset dictionary are player-supplied names.
        if (unsafeKeys.test(key) || (node !== presetNames && secretFields.test(key)))
            throw new Error('数据中含有凭据或不支持的字段：' + key)
        checkPlayerFields(node[key], presetNames)
    }
}

export function validateBackup(pack) {
    if (pack?.format !== format || pack.version !== 1 || !/^[a-f0-9]{32}$/.test(pack.backupId || ''))
        throw new Error('备份格式或版本不受支持')
    if (!Array.isArray(pack.accounts) || !pack.accounts.length) throw new Error('备份缺少账号')
    const ids = new Set()
    for (const account of pack.accounts) {
        if (!id(account?.id) || ids.has(account.id) || typeof account.name !== 'string') throw new Error('备份账号标识或名称无效')
        ids.add(account.id)
        const { data, history } = account
        const invalid = field => { throw new Error(`账号「${account.name}」的 ${field} 数据无效`) }
        if (!object(data)) invalid('档案')
        for (const [field] of profileDomains) {
            const value = data[field]
            if (value !== null && !object(value) && !(field === 'kumi' && Array.isArray(value))) invalid(field)
        }
        if (data.artifacts && slots.some(slot => data.artifacts[slot] !== undefined && !Array.isArray(data.artifacts[slot]))) invalid('圣遗物')
        if (data.presets && Object.values(data.presets).some(p => !object(p) || !object(p.item))) invalid('角色预设')
        if (data.miyoushe?.entries !== undefined && !Array.isArray(data.miyoushe.entries)) invalid('UID 角色')
        if (data.teamDpsConfigurations && !Array.isArray(data.teamDpsConfigurations.entries)) invalid('轴库')
        if (Object.hasOwn(data, 'dslLibrary') && data.dslLibrary !== null && !Array.isArray(data.dslLibrary)) invalid('dslLibrary')
        if (!id(history?.nextId) || !Array.isArray(history.records)) invalid('历史索引')
        const rows = new Set()
        for (const record of history.records) {
            const row = record?.row
            if (!id(row?.id) || row.id >= history.nextId || rows.has(row.id) || !object(record.detail)) invalid('历史详情 ' + (row?.id ?? ''))
            rows.add(row.id)
        }
        checkPlayerFields(data, data.presets)
        checkPlayerFields(history)
    }
    if (!ids.has(pack.currentAccountId)) throw new Error('备份缺少当前账号')
    return pack
}

// All reads issued by a caller belong to the same IndexedDB transaction.
export async function captureBackup(get, appVersion, preferences) {
    const registry = stored(await get('mona_accounts'))
    if (!registry) throw new Error('本地账号列表尚未就绪')
    const accounts = await Promise.all(registry.allAccounts.map(async ({ id, name }) => {
        const fields = await Promise.all(backupDomains.map(async ([field, type]) => {
            const [value, taskFields] = await Promise.all([get(accountKey(type, id)),
                field === 'teamDpsTasks' ? get(teamDpsTaskFieldsKey(id)) : null])
            return [field, mergeTeamDpsTaskFields(stored(value), stored(taskFields)) ?? null]
        }))
        const key = historyKey(id)
        const index = stored(await get(key)) ?? { nextId: 1, entries: [] }
        const records = await Promise.all(index.entries.map(async row => {
            const detail = stored(await get(key + '_' + row.id))
            if (detail == null) throw new Error(`账号「${name}」的历史记录 ${row.id} 缺少详情`)
            // A persisted running row after a previous crash has the same semantics as history.load().
            return { row: row.status === 'running' ? { ...row, status: 'interrupted' } : row, detail }
        }))
        return { id, name, data: Object.fromEntries(fields), history: { nextId: index.nextId, records } }
    }))
    const backupId = Array.from(crypto.getRandomValues(new Uint8Array(16)), n => n.toString(16).padStart(2, '0')).join('')
    return validateBackup({ format, version: 1, backupId, appVersion, exportedAt: new Date().toISOString(),
        currentAccountId: registry.currentAccountId, accounts, preferences })
}

export function backupCounts({ data, history }) {
    const uids = new Set(Object.keys(data.miyoushe?.snapshots || {}))
    for (const entry of data.miyoushe?.entries || []) uids.add(String(entry.uid))
    return { uids: uids.size, artifacts: slots.reduce((sum, slot) => sum + (data.artifacts?.[slot]?.length || 0), 0),
        axes: data.teamDpsConfigurations?.entries.length || 0, history: history.records.length }
}

function equipmentStats(piece) {
    if (!Array.isArray(piece.normalTags)) return null
    const tags = [piece.mainTag, ...piece.normalTags]
    if (!tags.every(tag => typeof tag?.name === 'string' && Number.isFinite(tag.value))) return null
    const [main, ...sub] = tags.map(({name, value}) => [name, value])
    return JSON.stringify([main, sub.sort()])
}

function sameEquipment(a, b, stats) {
    return a.setName === b.setName && a.position === b.position && a.star === b.star && a.level === b.level
        && equipmentStats(a) === stats
}

function restoreRosterArtifactLinks(data) {
    const roster = data.miyoushe
    if (!roster?.entries?.length || !roster.uidArtifactIds || !data.artifacts) return data
    const inventory = new Map()
    for (const slot of slots) {
        for (const piece of data.artifacts[slot] || []) {
            if (Number.isSafeInteger(piece?.id) && piece.id >= 0)
                inventory.set(piece.id, inventory.has(piece.id) ? null : piece)
        }
    }
    const ownedBy = new Map()
    for (const [uid, ids] of Object.entries(roster.uidArtifactIds)) {
        if (!Array.isArray(ids)) continue
        for (const pieceId of ids) {
            const owner = ownedBy.get(pieceId)
            ownedBy.set(pieceId, owner === undefined || owner === uid ? uid : null)
        }
    }
    const presets = data.presets && { ...data.presets }
    const liveLinks = new Map(), missingLinks = new Map(), claims = new Map(), proposals = []
    const linkedPreset = row => {
        const preset = presets?.[row.presetName]
        return preset?.item?.miyousheKey === row.key ? preset : undefined
    }
    for (const row of roster.entries) {
        if (!Array.isArray(row.artifactIds)) continue
        for (const oldId of row.artifactIds) {
            if (Number.isSafeInteger(oldId) && oldId >= 0 && !inventory.has(oldId)) {
                missingLinks.set(oldId, (missingLinks.get(oldId) ?? 0) + 1)
            }
        }
        for (const existingId of [...row.artifactIds, ...(linkedPreset(row)?.item.artifactIds || [])]) {
            if (!inventory.has(existingId)) continue
            if (!liveLinks.has(existingId)) liveLinks.set(existingId, new Set())
            liveLinks.get(existingId).add(row.key)
        }
    }
    for (const row of roster.entries) {
        if (!Array.isArray(row.artifactIds) || !Array.isArray(row.equippedArtifacts)) continue
        const uid = String(row.uid), owned = roster.uidArtifactIds[uid]
        if (!Array.isArray(owned)) continue
        const candidates = [...new Set(owned)].map(pieceId => inventory.get(pieceId)).filter(Boolean)
        for (const [index, oldId] of row.artifactIds.entries()) {
            if (missingLinks.get(oldId) !== 1) continue
            const saved = row.equippedArtifacts.find(piece => piece?.position === slots[index])
            const stats = saved && equipmentStats(saved)
            if (!stats) continue
            const matches = candidates.filter(candidate => sameEquipment(candidate, saved, stats))
            if (matches.length !== 1) continue
            const replacement = matches[0].id
            if (ownedBy.get(replacement) !== uid) continue
            if ([...(liveLinks.get(replacement) || [])].some(key => key !== row.key)) continue
            proposals.push({ row, index, oldId, replacement })
            claims.set(replacement, (claims.get(replacement) ?? 0) + 1)
        }
    }
    const restored = new Map()
    const rosterLoadouts = roster.rosterLoadouts && { ...roster.rosterLoadouts }
    for (const { row, index, oldId, replacement } of proposals) {
        if (claims.get(replacement) !== 1) continue
        if (!restored.has(row)) restored.set(row, { ...row, artifactIds: [...row.artifactIds] })
        restored.get(row).artifactIds[index] = replacement
        const state = rosterLoadouts?.[row.key]
        if (state) {
            const replaceSlot = ids => ids.map((id, slot) => slot === index && id === oldId ? replacement : id)
            rosterLoadouts[row.key] = {
                ...state,
                ...(state.original && { original: replaceSlot(state.original) }),
                ...(state.draft && { draft: replaceSlot(state.draft) }),
                configs: state.configs.map(config => ({ ...config, ids: replaceSlot(config.ids) }))
            }
        }
        const preset = linkedPreset(row)
        if (preset?.item.artifactIds?.[index] === oldId) {
            const artifactIds = [...preset.item.artifactIds]
            artifactIds[index] = replacement
            presets[row.presetName] = { ...preset, item: { ...preset.item, artifactIds } }
        }
    }
    if (!restored.size) return data
    return { ...data, ...(presets && { presets }),
        miyoushe: { ...roster, ...(rosterLoadouts && { rosterLoadouts }),
            entries: roster.entries.map(row => restored.get(row) ?? row) } }
}

// Rebuild a readable account in a new database without changing its ID or equipment links.
export function accountRecords(account, target = account.id, data = account.data) {
    const entries = []
    for (const [field, type] of backupDomains) {
        if (Object.hasOwn(data, field)) entries.push([accountKey(type, target), data[field]])
    }
    const key = historyKey(target), rows = []
    for (const { row, detail } of account.history.records) {
        rows.push({ ...row, accountId: target })
        entries.push([key + '_' + row.id, detail])
    }
    entries.push([key, { nextId: account.history.nextId, entries: rows }])
    return entries
}

export function appendBackup(pack, registry, keys) {
    const receipt = 'mona_imported_backup_' + pack.backupId
    if (keys.includes(receipt)) throw new Error('这份备份已导入')
    const firstId = nextAccountId(registry, keys)
    const allAccounts = [...registry.allAccounts], entries = [], imported = []
    for (const account of pack.accounts) {
        const target = firstId + imported.length
        if (!id(target)) throw new Error('无法分配新的本地账号编号')
        allAccounts.push({ id: target, name: account.name })
        imported.push(target)
        entries.push(...accountRecords(account, target, restoreRosterArtifactLinks(account.data)))
    }
    entries.push(['mona_accounts', { ...registry, allAccounts, lastAccountId: imported.at(-1) }], [receipt, imported])
    return entries
}
