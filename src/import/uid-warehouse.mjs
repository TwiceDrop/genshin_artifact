import { artifactFingerprint, POSITIONS } from './miyoushe.mjs'
import { selectUidInventory } from './uid-inventory.mjs'
import { artifactImportContext } from './level-zero-match.cjs'
import mapping from './data/good-character-mapping.mjs'

// GOOD includes unequipped pieces. Matching consumes each existing piece at most once.
export function mergeUidWarehouse(uid, pieces, draft, removeUnseen = false, sets) {
    const { roster, presets, inventory, groups } = draft
    const equipped = sets && new Map()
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
    const seen = new Set()
    let added = 0
    for (const piece of pieces) {
        let id = pool.get(artifactFingerprint(piece))?.pop()
        if (id === undefined) { id = inventory.addArtifact(piece); added++ }
        seen.add(id)
        if (equipped && piece.equip) {
            const wearer = sets.wearers.get(piece)
            const key = mapping.characterAliases[wearer] || wearer
            if (!equipped.has(key)) equipped.set(key, { title: piece.equip, ids: POSITIONS.map(() => null) })
            equipped.get(key).ids[POSITIONS.indexOf(piece.position)] = id
        }
    }
    if (equipped?.size && sets.complete) {
        draft.editGroups().syncImportSets('good:' + uid, equipped, { partial: !removeUnseen, backup: sets.backup })
    }
    let removed = 0
    if (context) {
        // Matching uses the previous groups. Cleanup uses the final groups, including backups.
        const { protectedIds } = draft.groups === groups ? context : artifactImportContext(presets.presets.value, draft.groups, data, draft.tasks)
        for (const id of owned) {
            if (seen.has(id) || protectedIds.has(id) || context.owners.get(id).size !== 1
                || !inventory.artifacts.value.has(id)) continue
            inventory.removeArtifact(id)
            owned.delete(id)
            removed++
        }
    }
    ownership[uid] = [...new Set([...owned, ...seen])]
    return { added, reused: pieces.length - added, removed }
}
