import localforage from "localforage"
import { appendBackup, captureBackup } from './account-backup.mjs'
import { accountProtection } from './account-protection.mjs'
import { accountOwnerId, lastAllocatedAccountId } from './account-storage.mjs'
import { SYNC_KEY, LOCAL_GENERATIONS_KEY } from '@/cloud/profile-sync-core.mjs'

const BACKEND_META_KEY = 'backend_meta'
const BACKEND_VERSION = 1

export interface BackendMeta {
    version: number;
    lastModified: number;
}

export interface AccountRegistry {
    currentAccountId: number
    allAccounts: { id: number; name: string }[]
    lastAccountId?: number
}

interface AccountMutation {
    registry: AccountRegistry
    entries?: [string, any][]
    removals?: string[]
}

interface AccountMutationOptions {
    scanKeys?: boolean
    initialRegistry?: AccountRegistry
    deletedId?: number
    source?: string
    beforeWrite?: () => void
}

interface LocalCloudBinding {
    bindingId: string
    localAccountId: number
}

interface LocalCloudMetadata {
    bindings: LocalCloudBinding[]
}

const accountRegistryKey = 'mona_accounts'
const stored = (value: any) => typeof value === 'string' ? JSON.parse(value) : value
const withLiveBindings = (sync: LocalCloudMetadata, live: Set<number>) => ({
    ...sync, bindings: sync.bindings.filter(binding => live.has(binding.localAccountId)),
})
class AccountRemovedError extends Error {
    constructor(accountId: number) { super('本地账号不存在：' + accountId) }
}

function genMeta(): BackendMeta {
    return {
        version: BACKEND_VERSION,
        lastModified: new Date().getTime(),
    }
}

function requestValue<T>(request: IDBRequest<T>): Promise<T> {
    return new Promise((resolve, reject) => {
        request.onsuccess = () => resolve(request.result)
        request.onerror = () => reject(request.error)
    })
}

interface AccountTransaction {
    get(key: string): Promise<any>
    getAllKeys(): Promise<IDBValidKey[]>
    put(value: any, key: string): void
    delete(key: string): void
}

const cloneValue = (value: any) => value == null ? value : JSON.parse(JSON.stringify(value))

async function scanAccountKeys(store: AccountTransaction, registry: AccountRegistry) {
    const [keys, raw] = await Promise.all([store.getAllKeys(), store.get(SYNC_KEY)])
    const sync: LocalCloudMetadata | undefined = stored(raw)
    // Older installations may retain a local binding after its account was deleted.
    for (const binding of sync?.bindings ?? []) {
        registry.lastAccountId = Math.max(registry.lastAccountId ?? 0, binding.localAccountId)
    }
    return keys
}

async function openLocalDatabase() {
    await localforage.ready()
    if (localforage.driver() !== localforage.INDEXEDDB) throw new Error('此操作需要 IndexedDB 存储')
    const name = localforage.config('name') as string
    return { db: await requestValue(indexedDB.open(name)), storeName: localforage.config('storeName') as string }
}

/**
 * 假设这个存储是足够快的
 */
class LocalBackend {
    // localforage apis all return Promise

    // clear = localforage.clear.bind(localforage)
    // getItem = localforage.getItem.bind(localforage)
    // setItem = localforage.setItem.bind(localforage)
    // removeItem = localforage.removeItem.bind(localforage)

    exportContent(): Promise<[[string, any][], BackendMeta]> {
        const content = [] as [string, any][]
        let meta: BackendMeta
        return localforage.iterate((value, key) => {
            if (key === BACKEND_META_KEY) {
                meta = value as BackendMeta
            } else {
                content.push([key, value])
            }
        }).then(() => [content, meta])
    }

    async importContent(content: [string, any][], meta: BackendMeta) {
        await localforage.clear()
        for (const [key, value] of content) {
            await localforage.setItem(key, value)
        }
        await localforage.setItem(BACKEND_META_KEY, meta)
    }

    async writeTransaction<T>(write: (store: AccountTransaction) => Promise<T>) {
        accountProtection.assertWritable()
        if (accountProtection.database) {
            // The recovered database is independent of the WebView. Publish only after the
            // native layer has sealed both the database and its exportable backup.
            const data = new Map<string, any>(accountProtection.database)
            const result = await write({
                get: async key => cloneValue(data.get(key)),
                getAllKeys: async () => Array.from(data.keys()),
                put: (value,key) => data.set(key,cloneValue(value)),
                delete: key => data.delete(key)
            })
            await accountProtection.checkpoint(data)
            return result
        }
        const { db, storeName } = await openLocalDatabase()
        try {
            const transaction = db.transaction(storeName, 'readwrite')
            const committed = new Promise<void>((resolve, reject) => {
                transaction.oncomplete = () => resolve()
                transaction.onabort = () => reject(transaction.error || new Error('本地存储写入已中止'))
            })
            let result: T
            const store = transaction.objectStore(storeName)
            try {
                result = await write({
                    get: key => requestValue(store.get(key)),
                    getAllKeys: () => requestValue(store.getAllKeys()),
                    put: (value,key) => store.put(value,key),
                    delete: key => store.delete(key)
                })
            }
            catch (error) {
                try { transaction.abort() } catch { /* A failed request may have already aborted the transaction. */ }
                await committed.catch(() => {})
                throw error
            }
            await committed
            if (accountProtection.active) await accountProtection.checkpoint()
            return result
        } finally { db.close() }
    }

    async batch(entries: [string, any][], removals: string[], meta: BackendMeta, beforeWrite?: () => void) {
        return this.writeTransaction(async store => {
            const accountIds = entries.map(([key]) => accountOwnerId(key)).filter((id): id is number => id !== undefined)
            if (accountIds.length || entries.some(([key]) => key === SYNC_KEY)) {
                const registry: AccountRegistry | null = stored(await store.get(accountRegistryKey))
                const live = new Set(registry?.allAccounts.map(({ id }) => id))
                for (const id of accountIds) if (!live.has(id)) throw new AccountRemovedError(id)
                entries = entries.map(([key, value]) => [key, key === SYNC_KEY
                    ? withLiveBindings(value, live) : value])
            }
            if (entries.some(([key]) => key === LOCAL_GENERATIONS_KEY)) {
                const sync: LocalCloudMetadata | undefined = stored(await store.get(SYNC_KEY))
                const bindingIds = new Set(sync?.bindings.map(binding => binding.bindingId))
                entries = entries.map(([key, value]) => [key, key === LOCAL_GENERATIONS_KEY
                    ? Object.fromEntries(Object.entries(value).filter(([id]) => bindingIds.has(id))) : value])
            }
            beforeWrite?.()
            for (const key of removals) store.delete(key)
            for (const [key, value] of entries) store.put(value, key)
            store.put(meta, BACKEND_META_KEY)
            return entries
        })
    }

    async mutateAccounts(prepare: (registry: AccountRegistry, keys: IDBValidKey[], initializing: boolean) => AccountMutation,
        meta: BackendMeta, { scanKeys, initialRegistry, deletedId, beforeWrite }: AccountMutationOptions) {
        return this.writeTransaction(async store => {
            const saved: AccountRegistry | undefined = stored(await store.get(accountRegistryKey))
            const registry = saved ?? initialRegistry
            if (!registry) throw new Error('本地账号列表尚未就绪')
            const keys = scanKeys ? await scanAccountKeys(store, registry) : []
            beforeWrite?.()
            const { registry: next, entries: pending = [], removals = [] } = prepare(registry, keys, !saved)
            const live = new Set(next.allAccounts.map(({ id }) => id))
            const entries = pending.map(([key, value]): [string, any] => [key, key === SYNC_KEY ? withLiveBindings(value, live) : value])
            const snapshot = JSON.parse(JSON.stringify(entries)) as [string, any][]
            snapshot.push([accountRegistryKey, next])
            if (deletedId !== undefined) {
                const sync: LocalCloudMetadata | undefined = stored(await store.get(SYNC_KEY))
                if (sync) {
                    const removed = new Set(sync.bindings.filter(binding => binding.localAccountId === deletedId).map(binding => binding.bindingId))
                    const generations = stored(await store.get(LOCAL_GENERATIONS_KEY))
                    snapshot.push([SYNC_KEY, { ...sync, bindings: sync.bindings.filter(binding => !removed.has(binding.bindingId)) }])
                    if (generations) snapshot.push([LOCAL_GENERATIONS_KEY,
                        Object.fromEntries(Object.entries(generations).filter(([id]) => !removed.has(id)))])
                }
            }
            for (const key of removals) store.delete(key)
            for (const [key, value] of snapshot) store.put(value, key)
            store.put(meta, BACKEND_META_KEY)
            return { registry: next, entries: snapshot, removals }
        })
    }

    async getMeta(): Promise<BackendMeta | null> {
        return await localforage.getItem(BACKEND_META_KEY)
    }

    async getItem(key: string) {
        const content = accountProtection.database ? cloneValue(accountProtection.database.get(key)) : await localforage.getItem(key)
        return typeof content === 'string' ? JSON.parse(content) : content
    }

    async updateAccountItem<T>(accountId: number, key: string, update: (value: T | null) => T | undefined, meta: BackendMeta) {
        return this.writeTransaction(async store => {
            const [value, rawAccounts] = await Promise.all([store.get(key), store.get(accountRegistryKey)])
            const accounts = stored(rawAccounts)
            if (!accounts?.allAccounts.some((entry: { id: number }) => entry.id === accountId)) return
            const next = update(stored(value) ?? null)
            if (next !== undefined) {
                store.put(next, key)
                store.put(meta, BACKEND_META_KEY)
            }
            return next
        })
    }

    async setItem(key: string, value: any, meta: BackendMeta) {
        if (accountProtection.active || accountOwnerId(key) !== undefined || key === SYNC_KEY || key === LOCAL_GENERATIONS_KEY) {
            return this.batch([[key, value]], [], meta)
        }
        await localforage.setItem(key, value)
        await localforage.setItem(BACKEND_META_KEY, meta)
        return [[key, value]] as [string, any][]
    }

    async removeItem(key: string, meta: BackendMeta) {
        if (accountProtection.active) return this.batch([], [key], meta)
        await localforage.removeItem(key)
        await localforage.setItem(BACKEND_META_KEY, meta)
    }
}

class ModifiedExternallyError extends Error {}

/**
 * 1. 文件读写API速度较慢，但同一时间可能有多个写请求，因此有写优化（仅保留最后一次写）
 * 2. 考虑到文件可能会被外部修改（云盘同步），内部在内存维护一个元数据以及一个元数据文件的handle
 *    每次写之前检查两个元数据的一致性，若不一致立刻断开连接
 * 3. 写的API返回promise，但如果后续有新的写入，这次写入可能被忽略
 * 4. 提供一个等待所有写完成的接口（须保证接口返回前无新的写请求）
 * 5. 读的API返回的是对该key的所有写完成之后的内容
 */
class FileBackend {
    private dirHandle: any = null
    private metaFileHandle: any = null
    private meta: BackendMeta | null = null
    private keyWriteSequence: Map<string, Promise<void>> = new Map()

    private async clear() {
        this.metaFileHandle = null
        const promises = []
        for await (const name of this.dirHandle.keys()) {
            promises.push(this.dirHandle.removeEntry(name))
        }
        await Promise.all(promises)
    }

    private async readMeta(): Promise<BackendMeta | null> {
        if (!this.metaFileHandle) {
            return null
        }
        try {
            const file = await this.metaFileHandle.getFile()
            return JSON.parse(await file.text())
        } catch (err: any) {
            if (err.name !== 'NotFoundError') {
                this.metaFileHandle = null
                console.error(err)
            }
            return null
        }
    }

    private async checkMeta() {
        const meta = await this.readMeta()
        if (!(this.meta?.version === meta?.version && this.meta?.lastModified === meta?.lastModified)) {
            throw new ModifiedExternallyError()
        }
    }

    private async updateMeta(meta: BackendMeta) {
        if (!this.metaFileHandle) {
            this.metaFileHandle = await this.dirHandle!.getFileHandle(BACKEND_META_KEY + '.json', { create: true })
        }
        const writable = await this.metaFileHandle.createWritable()
        await writable.write(JSON.stringify(meta))
        await writable.close()
        this.meta = Object.assign({}, meta)
    }

    private async write(key: string, value: string) {
        const filename = key + '.json'
        const fileHandle = await this.dirHandle!.getFileHandle(filename, { create: true })
        const writable = await fileHandle.createWritable()
        await writable.write(value)
        await writable.close()
    }

    private async delete(key: string) {
        const filename = key + '.json'
        try {
            const fileHandle = await this.dirHandle!.getFileHandle(filename)
            await fileHandle.remove()
        } catch (err: any) {
            if (err.name !== 'NotFoundError') {
                console.error(err)
            }
        }
    }

    async prompt() {
        if (this.dirHandle !== null) {
            return true
        }
        try {
            this.dirHandle = await (window as any).showDirectoryPicker({
                mode: 'readwrite'
            })
        } catch (err) {
            return false
        }
        try {
            this.metaFileHandle = await this.dirHandle.getFileHandle(BACKEND_META_KEY + '.json')
            this.meta = await this.readMeta()
        } catch (err) {
            this.metaFileHandle = null
            this.meta = null
        }
        return true
    }

    disconnect() {
        this.dirHandle = null
    }

    connected() {
        return this.dirHandle !== null
    }

    async allWritten() {
        if (!this.dirHandle) {
            throw new Error('The file backend is not connected')
        }
        while (this.keyWriteSequence.size > 0) {
            await Promise.all(Array.from(this.keyWriteSequence.values()))
        }
    }

    async exportContent(): Promise<[[string, any][], BackendMeta]> {
        await this.allWritten()
        const promises = []
        for await (const entry of this.dirHandle.values()) {
            const promise = (entry.getFile() as Promise<File>)
                .then(file => file.text())
                .then(text => [entry.name.slice(0, -5), JSON.parse(text)] as [string, any])
            promises.push(promise)
        }
        const result = await Promise.all(promises)
        let meta: BackendMeta
        const content = result.filter((value) => {
            if (value[0] === BACKEND_META_KEY) {
                meta = value[1]
                return false
            } else {
                return true
            }
        })
        return [content, meta!]
    }

    async importContent(content: [string, any][], meta: BackendMeta) {
        if (!this.dirHandle) {
            throw new Error('file backend is not connected')
        }
        await this.clear()
        await Promise.all(content.map(value => this.write(value[0], JSON.stringify(value[1]))))
        await this.updateMeta(meta)
    }

    async getMeta() {
        await this.allWritten()
        return await this.readMeta()
    }

    async getItem(key: string) {
        if (!this.dirHandle) {
            throw new Error('file backend is not connected')
        }
        while (true) {
            const seq = this.keyWriteSequence.get(key)
            if (seq) {
                await seq
            } else {
                break
            }
        }
        const filename = key + '.json'
        try {
            const fileHandle = await this.dirHandle.getFileHandle(filename)
            const file = await fileHandle.getFile()
            return JSON.parse(await file.text())
        } catch (err: any) {
            if (err.name !== 'NotFoundError') {
                console.error(err)
            }
            return null
        }
    }

    private pushIntoWriteSequence(key: string, func: () => Promise<void>, meta: BackendMeta) {
        if (!this.dirHandle) {
            throw new Error('file backend is not connected')
        }
        let lastPromise = this.keyWriteSequence.get(key) ?? Promise.resolve()
        const thisPromise = lastPromise
            .then(() => {
                if (this.keyWriteSequence.get(key) === thisPromise) {
                    return this.checkMeta()
                        .then(() => func())
                        .then(() => this.updateMeta(meta))
                        .then(() => {
                            if (this.keyWriteSequence.get(key) === thisPromise) {
                                this.keyWriteSequence.delete(key)
                            }
                        })
                }
            })
        this.keyWriteSequence.set(key, thisPromise)
        return thisPromise
    }

    setItem(key: string, value: any, meta: BackendMeta) {
        const fileValue = JSON.stringify(value)
        return this.pushIntoWriteSequence(key, () => this.write(key, fileValue), meta)
    }

    removeItem(key: string, meta: BackendMeta) {
        return this.pushIntoWriteSequence(key, () => this.delete(key), meta)
    }
}

function isWindowActive() {
    return new Promise((resolve, reject) => {
        let timeoutHandle: number
        let animeHandle = window.requestAnimationFrame(() => {
            window.clearTimeout(timeoutHandle)
            resolve(true)
        })
        timeoutHandle = window.setTimeout(() => {
            window.cancelAnimationFrame(animeHandle)
            resolve(false)
        }, 50)
    })
}

class MixedBackend {
    private writeQueue: Promise<void> = Promise.resolve()
    private writeErrors = new Map<string, any>()
    private mutationListeners = new Set<(event: any) => void>()

    subscribeMutations(callback: (event: any) => void) {
        this.mutationListeners.add(callback)
        return () => this.mutationListeners.delete(callback)
    }

    private enqueue(keys: string[], action: () => Promise<void>, event?: any) {
        if (accountProtection.blocked) return Promise.reject(new Error('Account storage paused'))
        const task = this.writeQueue.then(() => {
            accountProtection.assertWritable()
            return action()
        })
        this.writeQueue = task.then(() => { for (const key of keys) this.writeErrors.delete(key) }, error => {
            for (const key of keys) {
                if (error instanceof AccountRemovedError) this.writeErrors.delete(key)
                else this.writeErrors.set(key, error)
            }
        })
        if (event) for (const callback of this.mutationListeners) callback(event)
        return task
    }
    constructor(
        private fileBackend = new FileBackend(),
        private localBackend = new LocalBackend(),
        private callbacks: Record<string, Function> = {}
    ) {}

    on(event: string, callback: Function) {
        this.callbacks[event] = callback
    }

    disconnectFileBackend() {
        this.fileBackend.disconnect()
        this.callbacks['cancelFileBackend']?.apply(undefined)
    }

    async prompt() {
        if (accountProtection.active) return null
        if (!(await this.fileBackend.prompt())) {
            return null
        }
        return [
            await this.localBackend.getMeta(),
            await this.fileBackend.getMeta(),
        ]
    }

    async sync(type: string) {
        if (accountProtection.active) throw new Error('Directory sync unavailable on Android')
        if (type === 'local') {
            await this.fileBackend.importContent(...await this.localBackend.exportContent())
        } else if (type === 'file') {
            await this.localBackend.importContent(...await this.fileBackend.exportContent())
        }
    }

    async allReady() {
        let pending: Promise<void>
        do { pending = this.writeQueue; await pending } while (pending !== this.writeQueue)
        if (this.writeErrors.size) throw this.writeErrors.values().next().value
        if (this.fileBackend.connected()) await this.fileBackend.allWritten()
    }

    async clearAndroidAccounts(save: (pack: any) => Promise<unknown>) {
        let switched = false
        await this.enqueue([], async () => {
            if (this.writeErrors.size) throw this.writeErrors.values().next().value
            switched = await accountProtection.clearAfterExport(save)
        })
        return switched
    }

    async captureWebAccounts() {
        const { db, storeName } = await openLocalDatabase()
        try {
            const store = db.transaction(storeName).objectStore(storeName)
            const get = (key: string) => requestValue(store.get(key))
            const [raw, meta, keys] = await Promise.all([get(accountRegistryKey), get('mona_meta'), requestValue(store.getAllKeys())])
            const registry = stored(raw)
            if (!registry) {
                if (meta || keys.some(key => accountOwnerId(key) !== undefined)) throw new Error('Missing local account index')
                return null
            }
            const pack = await captureBackup(get, process.env.MONA_VERSION, {})
            return {...pack, lastAccountId:lastAllocatedAccountId(registry, keys)}
        } finally { db.close() }
    }

    async exportBackup(version: string, preferences: object) {
        await this.allReady()
        if (accountProtection.database) {
            const data = accountProtection.database
            return captureBackup((key: string) => cloneValue(data.get(key)), version, preferences)
        }
        const { db, storeName } = await openLocalDatabase()
        try {
            const store = db.transaction(storeName).objectStore(storeName)
            return await captureBackup((key: string) => requestValue(store.get(key)), version, preferences)
        } finally { db.close() }
    }

    importBackup(pack: any) {
        return this.enqueue([], async () => {
            await this.checkConsistency()
            const meta = genMeta()
            const entries = await this.localBackend.writeTransaction(async store => {
                const registry = stored(await store.get(accountRegistryKey))
                if (!registry) throw new Error('本地账号列表尚未就绪')
                const keys = await scanAccountKeys(store, registry)
                const rows = appendBackup(pack, registry, keys) as [string, any][]
                for (const [key, value] of rows) store.put(value, key)
                store.put(meta, BACKEND_META_KEY)
                return rows
            })
            try { await this.mirror(entries, [], meta) }
            catch (error) { throw new Error('备份已导入本机，目录镜像写入失败：' + String(error)) }
        }, { keys: [], source: 'backup' })
    }

    // startConsistencyCheck() {
    //     if (this.consistencyCheckHandle) {
    //         return
    //     }
    //     this.consistencyCheckHandle = window.setInterval(async () => {
    //         if (await isWindowActive()) {
    //             this.checkFileUpdate()
    //         }
    //     }, 5000)
    // }

    private async checkConsistency() {
        if (!this.fileBackend.connected()) {
            return
        }
        const localMeta = await this.localBackend.getMeta()
        const fileMeta = await this.fileBackend.getMeta()
        if (localMeta?.version === fileMeta?.version && localMeta?.lastModified === fileMeta?.lastModified) {
            return
        }
        console.log('localMeta', localMeta)
        console.log('fileMeta', fileMeta)
        alert('由于未知原因，本地目录与浏览器存储状态不一致，已停止与本地目录同步。\n' +
            '你可以手动重新同步。\n' +
            'Due to an unknown reason, local directory is inconsistent with the browser storage, synchronization has been stopped.\n' +
            'You can restart synchronization manually.')
        this.fileBackend.disconnect()
        this.callbacks['cancelFileBackend']?.apply(undefined)
        // TODO: check version
    }

    async getItem(key: string) {
        return await this.localBackend.getItem(key)
    }

    async mutateAccounts(prepare: (registry: AccountRegistry, keys: IDBValidKey[], initializing: boolean) => AccountMutation, options: AccountMutationOptions = {}) {
        let registry: AccountRegistry, mirrorError: unknown
        await this.enqueue([], async () => {
            await this.checkConsistency()
            const meta = genMeta()
            const result = await this.localBackend.mutateAccounts(prepare, meta, options)
            registry = result.registry
            for (const key of result.removals) this.writeErrors.delete(key)
            const keys = [...result.entries.map(([key]) => key), ...result.removals]
            for (const callback of this.mutationListeners) callback({
                keys, entries: result.entries, source: options.source || 'local', deletedId: options.deletedId,
            })
            try { await this.mirror(result.entries, result.removals, meta) }
            catch (error) { mirrorError = error }
        })
        return { registry: registry!, mirrorError }
    }

    setItem(key: string, value: any, options: { source?: string } = {}) {
        const snapshot = JSON.parse(JSON.stringify(value))
        return this.setSnapshot(key, snapshot, options.source || 'local')
    }

    async updateAccountItem<T>(accountId: number, key: string, update: (value: T | null) => T | undefined, confirmContext?: () => Promise<boolean>) {
        let next: T | undefined
        let mirrorError: unknown
        let contextError: { cause: unknown } | undefined
        await this.enqueue([key], async () => {
            await this.checkConsistency()
            if (confirmContext) {
                try { if (!await confirmContext()) return }
                catch (cause) { contextError = { cause }; return }
            }
            const meta = genMeta()
            next = await this.localBackend.updateAccountItem(accountId, key, update, meta)
            if (next !== undefined) {
                try { await this.mirror([[key, next]], [], meta) }
                catch (error) { mirrorError = error }
            }
        }, { keys: [key], source: 'local' })
        if (contextError) throw contextError.cause
        return { entries: next, mirrorError }
    }

    // Queue immediately under the captured account key. Give the UI a frame before
    // IndexedDB clones large equipment snapshots; hidden tabs must also make progress.
    setSnapshot(key: string, snapshot: any, source: string, afterPaint = false) {
        const paint = afterPaint && !document.hidden ? new Promise<void>(resolve => {
            const deadline = setTimeout(resolve, 80)
            requestAnimationFrame(() => setTimeout(() => { clearTimeout(deadline); resolve() }, 0))
        }) : null
        return this.enqueue([key], async () => {
            if (paint) await paint
            await this.checkConsistency()
            const meta = genMeta()
            const entries = await this.localBackend.setItem(key, snapshot, meta)
            await this.mirror(entries, [], meta)
        }, { keys: [key], entries: [[key, snapshot]], source })
    }

    removeItem(key: string, options: { source?: string } = {}) {
        return this.enqueue([key], async () => {
            await this.checkConsistency()
            const meta = genMeta()
            await this.localBackend.removeItem(key, meta)
            await this.mirror([], [key], meta)
        }, { keys: [key], entries: [], source: options.source || 'local' })
    }

    batch(entries: [string, any][], removals: string[] = [], options: { source?: string, beforeWrite?: () => void } = {}) {
        const snapshot = JSON.parse(JSON.stringify(entries)) as [string, any][], keys = [...snapshot.map(([key]) => key), ...removals]
        return this.enqueue(keys, async () => {
            await this.checkConsistency()
            options.beforeWrite?.()
            const meta = genMeta()
            const written = await this.localBackend.batch(snapshot, removals, meta, options.beforeWrite)
            await this.mirror(written, removals, meta)
        }, { keys, entries: snapshot, source: options.source || 'local' })
    }

    private async mirror(entries: [string, any][], removals: string[], meta: BackendMeta) {
        if (!this.fileBackend.connected()) return
        try {
            for (const key of removals) await this.fileBackend.removeItem(key, meta)
            for (const [key, value] of entries) await this.fileBackend.setItem(key, value, meta)
        } catch (error) {
            if (error instanceof ModifiedExternallyError) {
                this.disconnectFileBackend()
            }
            throw error
        }
    }

}

export default new MixedBackend()
