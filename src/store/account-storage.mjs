// History details have a second numeric suffix. The first one owns the key.
export function accountOwnerId(key) {
    const match = typeof key === 'string' && /^mona_account_[a-z_]+_(\d+)(?:_\d+)?$/.exec(key)
    return match ? Number(match[1]) : undefined
}

export function lastAllocatedAccountId(registry, keys) {
    let lastId = registry.lastAccountId ?? 0
    for (const { id } of registry.allAccounts) lastId = Math.max(lastId, id)
    for (const key of keys) lastId = Math.max(lastId, accountOwnerId(key) ?? 0)
    return lastId
}

export function nextAccountId(registry, keys) {
    const id = lastAllocatedAccountId(registry, keys) + 1
    if (!Number.isSafeInteger(id)) throw new Error('无法分配新的本地账号编号')
    return id
}
