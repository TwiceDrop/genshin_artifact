import { artifactFingerprint, POSITIONS } from './miyoushe.mjs'
import { selectUidInventory } from './uid-inventory.mjs'
import { artifactImportContext } from './level-zero-match.cjs'
import mapping from './data/good-character-mapping.mjs'

// GOOD includes unequipped pieces. Matching consumes each existing piece at most once.
export function mergeUidWarehouse(uid, pieces, draft, removeUnseen = false, sets = {}) {
    const { roster, presets, inventory, groups } = draft
    const equipped = sets.wearers && new Map()
    if (!pieces.length) return { added: 0, reused: 0, removed: 0 }
    const data = roster.data.value, ownership = data.uidArtifactIds ??= {}
    const owned = new Set(ownership[uid])
    const context = removeUnseen && artifactImportContext(presets.presets.value, groups, data, draft.tasks)
    const candidates = selectUidInventory(uid, data, presets.presets.value, inventory.artifacts.value, true)
    // The pool uses pop(). Consume identical copies in inventory order within each priority.
    if (equipped) candidates.reverse()
    if (context) {
        const priority = id => Number(owned.has(id)) * (context.protectedIds.has(id) ? 2 : 1)
        candidates.sort((a, b) => priority(a.id) - priority(b.id))
    }
    const pool = new Map()
    for (const piece of candidates) {
        const key = artifactFingerprint(piece)
        if (!pool.has(key)) pool.set(key, [])
        pool.get(key).push(piece.id)
    }
    // A roster scan already assigned inventory IDs. Reserve those copies before a
    // loose piece with identical stats can take the wearer's lock and roll history.
    const reserved = new Map(), wornSlots = new Set()
    for (const piece of pieces) {
        const wearer = piece.good?.location
        if (!wearer) continue
        const key = mapping.characterAliases[wearer] || wearer
        wornSlots.add(wearer + ':' + piece.position)
        const ids = pool.get(artifactFingerprint(piece))
        if (!ids) continue
        const preferred = sets.equippedIds?.get(key)?.[POSITIONS.indexOf(piece.position)]
        const index = sets.equippedIds ? ids.indexOf(preferred)
            : ids.findIndex(id => inventory.artifacts.value.get(id).good?.location === wearer)
        if (index >= 0) reserved.set(piece, ids.splice(index, 1)[0])
    }
    const seen = new Set()
    let added = 0
    for (const piece of pieces) {
        let id = reserved.get(piece) ?? pool.get(artifactFingerprint(piece))?.pop()
        if (id === undefined) { id = inventory.addArtifact(piece); added++ }
        else if (piece.good) {
            const stored = inventory.artifacts.value.get(id)
            stored.good = piece.good
            stored.equip = piece.equip
            if (piece.unactivatedTags.length) stored.unactivatedTags = piece.unactivatedTags
        }
        seen.add(id)
        if (equipped && piece.equip) {
            const wearer = sets.wearers.get(piece)
            const key = mapping.characterAliases[wearer] || wearer
            if (!equipped.has(key)) equipped.set(key, { title: piece.equip, ids: POSITIONS.map(() => null) })
            equipped.get(key).ids[POSITIONS.indexOf(piece.position)] = id
        }
    }
    // An incremental import can retain the old piece when a slot has changed.
    for (const piece of candidates) {
        if (owned.has(piece.id) && !seen.has(piece.id) && piece.good?.location &&
            wornSlots.has(piece.good.location + ':' + piece.position)) {
            piece.good.location = ''
            piece.equip = ''
        }
    }
    const unseen = context && new Set([...owned].filter(id =>
        !seen.has(id) && context.owners.get(id).size === 1 && inventory.artifacts.value.has(id)))
    if (equipped && sets.complete && (equipped.size || unseen?.size)) {
        draft.editGroups().syncImportSets('good:' + uid, equipped, {
            partial: !removeUnseen, backup: sets.backup, unseen,
        })
    }
    let removed = 0
    if (unseen?.size) {
        // Matching uses the previous groups. Cleanup uses the final groups, including backups.
        const { protectedIds } = draft.groups === groups ? context : artifactImportContext(presets.presets.value, draft.groups, data, draft.tasks)
        for (const id of unseen) {
            if (protectedIds.has(id)) continue
            inventory.removeArtifact(id)
            owned.delete(id)
            removed++
        }
    }
    ownership[uid] = [...new Set([...owned, ...seen])]
    return { added, reused: pieces.length - added, removed }
}
