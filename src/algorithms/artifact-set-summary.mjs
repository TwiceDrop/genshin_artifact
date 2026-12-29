/** @param {ReadonlyArray<{setName:string} | null | undefined>} items */
export function equippedSets(items) {
    const counts = new Map()
    for (const item of items) {
        if (item) counts.set(item.setName, (counts.get(item.setName) ?? 0) + 1)
    }
    return Array.from(counts, ([name, count]) => ({ name, count, effect: count >= 4 ? 4 : count >= 2 ? 2 : 0 }))
}

// Show active tiers, including both pairs, without treating the off-piece as a bonus.
export function presetSets(items, title) {
    if (items.filter(Boolean).length !== 5) return { label: '当前穿戴不完整' }
    const sets = equippedSets(items).filter(set => set.effect > 0)
    return {
        key: sets.length === 1 ? sets[0].name : undefined,
        label: sets.length ? sets.map(set => title(set.name) + ' ×' + set.effect).join(' + ') : '散件',
    }
}
