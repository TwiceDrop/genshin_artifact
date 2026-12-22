import { accountRecords, captureBackup, validateBackup } from './account-backup.mjs'
import { lastAllocatedAccountId, nextAccountId } from './account-storage.mjs'

export const rollbackMessage = '本地存档与上次保存不一致，已暂停写入和同步。请先导出备份，再检查存档。'

// Dates and export IDs change on every capture. Compare every player field instead.
const contents = pack => JSON.stringify([pack.currentAccountId, pack.accounts, pack.lastAccountId])

async function snapshot(data, appVersion) {
    const pack = await captureBackup(key => data.get(key), appVersion, {})
    pack.lastAccountId = data.get('mona_accounts').lastAccountId
    return pack
}

function recoveredDatabase(current, previous) {
    const data = new Map([['mona_meta', {version:1}]])
    const registry = {allAccounts:[], lastAccountId:0}
    for (const pack of [current, previous]) {
        if (pack) registry.lastAccountId = Math.max(registry.lastAccountId, lastAllocatedAccountId({
            allAccounts:pack.accounts, lastAccountId:pack.lastAccountId
        }, []))
    }
    function insert(account, id) {
        registry.allAccounts.push({id, name:account.name})
        for (const [key,value] of accountRecords(account,id)) data.set(key,value)
    }
    for (const account of current?.accounts ?? []) insert(account,account.id)
    for (const account of previous.accounts) {
        const id = nextAccountId(registry, [])
        registry.lastAccountId = id
        insert(account,id)
        if (account.id === previous.currentAccountId) registry.currentAccountId = id
    }
    data.set('mona_accounts',registry)
    return data
}

export function createAccountProtection() {
    let vault, readWeb, version = '', previous, current, failure, blocked, database
    let fingerprint, recovering = false, headKnown = false
    function stop(error) {
        failure = error
        blocked?.(error)
    }
    function assertWritable() {
        if (failure) throw failure
        if (recovering) throw new Error('Account storage paused')
    }
    async function checkpoint(next = database) {
        assertWritable()
        if (!vault) return
        try {
            current = next ? await snapshot(next, previous.appVersion) : await readWeb()
            if (!current && !previous) return
            if (!current) throw new Error('Missing account registry')
            const signature = contents(current)
            if (!next && signature === fingerprint) return
            const result = await vault.commit({expected:version, backup:JSON.stringify(current),
                database:next ? JSON.stringify([...next]) : undefined, recover:false})
            version = result.version
            database = next
            previous = current
            fingerprint = signature
        } catch (error) {
            stop(error)
            throw error
        }
    }
    return {
        async start(native, capture, run, onBlocked) {
            if (!native) return run()
            vault = native
            readWeb = capture
            blocked = onBlocked
            try {
                let saved, readError
                try {
                    saved = await vault.read()
                    version = saved.version
                    headKnown = typeof version === 'string'
                    if (saved.backup) previous = validateBackup(JSON.parse(saved.backup))
                    if (saved.error || !headKnown) throw new Error(saved.error || 'Missing backup generation')
                } catch (error) { readError = error }
                if (saved?.privateDatabase || saved?.database != null) {
                    database = new Map(JSON.parse(saved.database))
                    current = await snapshot(database, previous?.appVersion)
                } else current = await readWeb()
                if (readError) throw readError
                if (version && (!previous || !current || contents(previous) !== contents(current))) {
                    throw new Error('Account state differs from private backup')
                }
                if (previous) fingerprint = contents(previous)
                else if (current) await checkpoint()
            } catch (error) {
                if (!failure) stop(error)
                return
            }
            return run()
        },
        async clearAfterExport(save) {
            assertWritable()
            if (!vault || !current) throw new Error('Missing account registry')
            const original = current
            const result = await save(original)
            if (result?.saved !== true) return false
            assertWritable()
            if (current !== original) throw new Error(rollbackMessage)
            const id = nextAccountId({allAccounts:original.accounts, lastAccountId:original.lastAccountId}, [])
            const next = new Map([['mona_meta',{version:1}],['mona_accounts',{
                allAccounts:[{id, name:'default'}], currentAccountId:id, lastAccountId:id
            }]])
            recovering = true
            try {
                const backup = await snapshot(next, original.appVersion)
                await vault.commit({expected:version, backup:JSON.stringify(backup),
                    database:JSON.stringify([...next]), recover:true})
                return true
            } catch (error) {
                recovering = false
                throw error
            }
        },
        get canRecover() { return !!(failure && headKnown && (previous || current) && !recovering) },
        async recover() {
            if (!this.canRecover) throw new Error('Recovery unavailable')
            recovering = true
            try {
                const source = previous || current
                const next = recoveredDatabase(previous ? current : null, source)
                const backup = await snapshot(next,source.appVersion)
                await vault.commit({expected:version, backup:JSON.stringify(backup),
                    database:JSON.stringify([...next]), recover:true})
            } catch (error) {
                recovering = false
                throw error
            }
        },
        checkpoint, assertWritable,
        get current() { return current },
        get previous() { return previous },
        get database() { return database },
        get active() { return !!vault },
        get blocked() { return !!failure }
    }
}

export const accountProtection = createAccountProtection()
