// Inventory IDs belong to this account only. Only the game-visible data leaves the queue.
export function createLoadoutQueue(entries = []) {
    function conflicts() {
        const pieces = new Map()
        for (const {role, ids} of entries) {
            ids.forEach((id, i) => {
                if (!pieces.has(id)) pieces.set(id, {id, slot: role.artifacts[i].slot, owners: []})
                pieces.get(id).owners.push(role.name)
            })
        }
        return [...pieces.values()].filter(piece => piece.owners.length > 1)
    }

    return {
        entries,
        add(builds) {
            for (const build of builds) {
                const index = entries.findIndex(entry => entry.role.id === build.role.id)
                if (index < 0) entries.push(build)
                else entries.splice(index, 1, build)
            }
        },
        remove(id) {
            const index = entries.findIndex(entry => entry.role.id === id)
            if (index >= 0) entries.splice(index, 1)
        },
        clear() { entries.splice(0) },
        conflicts,
        plan() {
            const [conflict] = conflicts()
            if (conflict) throw new Error('圣遗物冲突：' + conflict.owners.join('、'))
            return {format: 'artifact-loadout', version: 1, characters: entries.map(entry => entry.role)}
        },
    }
}
