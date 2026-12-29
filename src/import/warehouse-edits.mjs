import { goodArtifactStats } from './data/good-artifact-keys.mjs'
import { POSITIONS } from './miyoushe.mjs'

// Compare in display units so a rounded percentage can be entered exactly as shown.
export function mainStatWithinLimit(input, limit) {
    const value = Number(input)
    return value > 0 && value <= Number(limit)
}

// Only live links are editable. Original imports, calculation history and undo records are snapshots.
function* equipmentLinks({ data, presets, groups }) {
    for (const row of data.entries) yield [row, 'artifactIds', -1]
    for (const { item } of Object.values(presets)) yield [item, 'artifactIds', -1]
    for (const group of groups) yield [group, 'artifactIds', null]
    for (const loadouts of Object.values(data.rosterLoadouts || {})) {
        yield [loadouts, 'original', -1]
        yield [loadouts, 'draft', -1]
        for (const config of loadouts.configs) yield [config, 'ids', -1]
    }
}

export function hasEquipmentLinks(context, item) {
    if (item.good?.location || item.equip) return true
    for (const [owner, field] of equipmentLinks(context)) {
        if (owner[field]?.includes(item.id)) return true
    }
    return false
}

export function detachWarehouseArtifacts(context, ids, { deleted }) {
    const { data, presets } = context
    // A portable copy can otherwise bring the old piece back on the next calculation.
    for (const row of data.entries) {
        const saved = presets[row.presetName]?.item.artifactIds
        if (!row.equippedArtifacts) continue
        const remaining = row.equippedArtifacts.filter(piece => {
            const index = POSITIONS.indexOf(piece.position)
            return !ids.has(row.artifactIds?.[index]) && !ids.has(saved?.[index])
        })
        if (remaining.length !== row.equippedArtifacts.length) row.equippedArtifacts = remaining
    }
    for (const [owner, field, empty] of equipmentLinks(context)) {
        if (owner[field]?.some(id => ids.has(id))) {
            owner[field] = owner[field].map(id => ids.has(id) ? empty : id)
        }
    }
    if (deleted) {
        for (const [uid, owned] of Object.entries(data.uidArtifactIds || {})) {
            if (owned.some(id => ids.has(id))) data.uidArtifactIds[uid] = owned.filter(id => !ids.has(id))
        }
    }
}

// Reconcile imported fields only for manual edits. Imports and undo supply their own metadata.
export function warehouseArtifactEdit(item, draft, [minRolls, maxRolls]) {
    const edit = { ...draft }
    const pending = item.unactivatedTags?.[0]
    if (pending && (item.star !== draft.star || draft.normalTags.length === 4 ||
        draft.mainTag.name === pending.name || draft.normalTags.some(tag => tag.name === pending.name))) {
        edit.unactivatedTags = []
    }
    const moved = item.position !== draft.position
    if (moved && item.equip) edit.equip = ''
    if (!item.good) return edit

    const good = { ...item.good }
    edit.good = good
    if (moved) good.location = ''
    const unchanged = (tag, tags) => tags.some(other => other.name === tag.name && other.value === tag.value)
    if (item.star !== draft.star || item.level !== draft.level || item.normalTags.length !== draft.normalTags.length ||
        draft.normalTags.some(tag => !unchanged(tag, item.normalTags))) {
        if (minRolls === maxRolls) good.totalRolls = minRolls
        else delete good.totalRolls
    }
    const retained = new Set()
    if (item.star === draft.star) {
        for (const tag of draft.normalTags) {
            if (unchanged(tag, item.normalTags)) retained.add(tag.name)
        }
        if (pending && (!edit.unactivatedTags || unchanged(pending, draft.normalTags))) retained.add(pending.name)
    }
    good.initialValues = Object.fromEntries(Object.entries(item.good.initialValues)
        .filter(([key]) => retained.has(goodArtifactStats[key])))
    return edit
}
