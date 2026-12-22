import { selectUidInventory } from './uid-inventory.mjs'
import { artifactFingerprint, POSITIONS as slots } from './miyoushe.mjs'
import { levelZeroMatches } from './level-zero-match.cjs'
const clone = value => JSON.parse(JSON.stringify(value))
const stats = new Set(['lifeStatic','lifePercentage','attackStatic','attackPercentage','defendStatic','defendPercentage','critical','criticalDamage','elementalMastery','recharge','cureEffect','fireBonus','waterBonus','thunderBonus','windBonus','iceBonus','rockBonus','dendroBonus','physicalBonus'])
const fail = text => { throw new Error(`角色预设：${text}`) }

const integer = (n, min, max) => Number.isInteger(n) && n >= min && n <= max
export function validateArtifact(a, catalog) {
    if (!a || !Object.hasOwn(catalog.artifacts, a.setName) || !slots.includes(a.position) || !integer(a.star, 1, 5) || !integer(a.level, 0, Math.min(20, a.star * 4)) || !Array.isArray(a.normalTags) || a.normalTags.length > 4) fail('圣遗物信息无效或未适配')
    for (const tag of [a.mainTag, ...a.normalTags]) if (!tag || !stats.has(tag.name) || !Number.isFinite(tag.value) || tag.value < 0) fail('圣遗物词条无效')
}

export function validateArtifacts(pieces, catalog) {
    if (!Array.isArray(pieces) || pieces.length > 5000) fail('数据数量异常')
    const byId = new Map()
    for (const a of pieces) {
        validateArtifact(a, catalog)
        if (!Number.isSafeInteger(a.id) || byId.has(a.id)) fail('装备编号重复或无效')
        byId.set(a.id, a)
    }
    return byId
}

// The same warehouse piece can be referenced by several exported presets.
export function presetArtifacts(entries, catalog) {
    const pieces = new Map()
    for (const entry of entries) {
        if (entry.artifacts === undefined) continue
        const ids = entry.item.artifactIds
        const available = validateArtifacts(entry.artifacts, catalog)
        if (!Array.isArray(ids) || ids.length !== slots.length || ids.some((id, i) => id !== -1 && available.get(id)?.position !== slots[i]))
            fail('角色引用了缺失的装备')
        for (const piece of entry.artifacts) {
            if (piece.id < 0 || ids[slots.indexOf(piece.position)] !== piece.id) fail('预设圣遗物部位与编号不符')
            if (pieces.has(piece.id) && JSON.stringify(pieces.get(piece.id)) !== JSON.stringify(piece)) fail('同一装备编号对应不同圣遗物')
            pieces.set(piece.id, piece)
        }
    }
    if (pieces.size > 5000) fail('数据数量异常')
    const result = [...pieces.values()]
    inspectPresetFields(result)
    return result
}

// Reject dangerous object keys even inside nested calculation parameters.
export function inspectPresetFields(value, depth = 0) {
    if (depth > 40) fail('嵌套层数过多')
    if (value && typeof value === 'object') for (const key of Object.keys(value)) {
        if (['__proto__','prototype','constructor','cookie','stoken','ltoken','cookie_token'].includes(key)) fail('包含不应传输的字段')
        inspectPresetFields(value[key], depth + 1)
    }
}

export function mergePresetArtifacts(uid, pieces, { roster, presets, inventory: store }) {
    const data = roster.data.value, inventory = store.artifacts.value
    const pool = new Map(), used = new Set(), mapping = new Map()
    const existing = selectUidInventory(uid, data, presets.presets.value, inventory, true)
    const zeroMatches = levelZeroMatches(existing, pieces)
    for (const a of existing) { const fp = artifactFingerprint(a); if (!pool.has(fp)) pool.set(fp, []); pool.get(fp).push(a.id) }
    for (const [index, a] of pieces.entries()) {
        let id = pool.get(artifactFingerprint(a))?.find(id => !used.has(id))
        if (id !== undefined && a.level === 0 && a.unactivatedTags?.length) {
            store.updateArtifact(id, { ...inventory.get(id), unactivatedTags: clone(a.unactivatedTags) })
        }
        const previous = zeroMatches[index]
        if (id === undefined && previous && !used.has(previous.id)) {
            id = previous.id
            if (a.level === 0) {
                const oldFingerprint = artifactFingerprint(previous)
                pool.set(oldFingerprint, pool.get(oldFingerprint).filter(value => value !== id))
                // Keep the live ID and its omit flag so saved equipment references remain valid.
                const { id: sourceId, contentHash, ...content } = clone(a)
                store.updateArtifact(id, { ...content, omit: previous.omit })
            }
        }
        const mapped = id === undefined ? store.addArtifact(a) : id
        mapping.set(a.id, mapped); used.add(mapped)
    }
    return mapping
}
