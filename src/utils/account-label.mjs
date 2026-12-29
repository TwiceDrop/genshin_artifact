// Use the same identifier on the account card and in UID refresh prompts.
export function accountNameSuffixes(accounts) {
    const names = new Set(), duplicates = new Set()
    for (const { name } of accounts) {
        if (names.has(name)) duplicates.add(name)
        names.add(name)
    }
    return new Map(accounts.map(({ id, name }) => [id, duplicates.has(name) ? ` · 账号 #${id}` : '']))
}
