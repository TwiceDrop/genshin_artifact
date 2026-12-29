import { computed, reactive, ref, watch, toRaw } from "vue"
import { deepCopy } from "@/utils/common"
import backend, { type AccountRegistry } from "../backend"
import { accountProtection } from '../account-protection.mjs'
import { useArtifactStore, watchContent as artifactWatchContent } from "./artifact"
import { useKumiStore, watchContent as kumiWatchContent } from "./kumi"
import { usePresetStore, watchContent as presetWatchContent } from "./preset"
import { useMiyousheStore, watchContent as miyousheWatchContent, watchComparisonSettings, captureRosterForStorage } from "./miyoushe"
import { statGainCache } from '../stat-gain-cache'
import { connectSavedRolePresets } from '@/import/role-presets'
import { removeAccountDraft } from '../single-calculation-draft'
import { accountOwnerId, lastAllocatedAccountId, nextAccountId } from '../account-storage.mjs'
import { calculationHistory } from '../calculation-history'

interface Account {
    id: number;
    name: string;
}

/**
 * localStorage scheme (version 1):
 * mona_meta: { version: 1 }
 * mona_accounts: { currentAccountId: Number, allAccounts: Account[], lastAccountId?: Number }
 * mona_account_artifacts_<id>: { flower: {...}, ... }
 * mona_account_presets_<id>: { ... }
 * mona_account_kumi_<id>: { ... }
 */
const VERSION_STORAGE = 1

interface MonaMeta {
    version: number
}

function createAccountStore() {
    const syncStatus = ref<'no sync' | 'syncing' | 'synced'>('no sync')
    const reloadGeneration = ref(0), applyingCloud = ref(false)

    const currentAccountId = ref<number>(1)
    const allAccounts = reactive<Account[]>([{
        id: 1,
        name: 'default'
    }])
    const currentAccountName = computed(() => {
        return allAccounts.find(a => a.id === currentAccountId.value)?.name
    })

    return {
        syncStatus, reloadGeneration, applyingCloud,

        currentAccountId,
        allAccounts,
        currentAccountName,

    }
}

let accountStore = createAccountStore()

export const useAccountStore = () => accountStore

const artifactStore = useArtifactStore()
const presetStore = usePresetStore()
const kumiStore = useKumiStore()

let loadingAccountData = false
let importRevision = 0
export const getImportRevision = () => importRevision

let accountChanges: Promise<unknown> = Promise.resolve()
function changeRegistry<T>(change: () => Promise<T>) {
    const next = accountChanges.then(change)
    accountChanges = next.catch(() => {})
    return next
}

function findAccount(registry: AccountRegistry, id: number) {
    const account = registry.allAccounts.find(account => account.id === id)
    if (!account) throw new Error('本地账号不存在')
    return account
}

function allocateAccount(registry: AccountRegistry, keys: IDBValidKey[], name: string) {
    const id = nextAccountId(registry, keys)
    registry.lastAccountId = id
    registry.allAccounts.push({ id, name })
    return id
}

async function publishRegistry(registry: AccountRegistry, accountId = accountStore.currentAccountId.value, refresh = false) {
    accountStore.allAccounts.splice(0, accountStore.allAccounts.length, ...registry.allAccounts)
    if (!registry.allAccounts.some(account => account.id === accountId)) accountId = registry.currentAccountId
    if (refresh || accountStore.currentAccountId.value !== accountId) {
        accountStore.currentAccountId.value = accountId
        await loadAccountData()
    }
}

export function commitUidImport(targetId: number, name: string | null, content: Record<string, any>, check: () => void) {
    return changeRegistry(async () => {
        const origin = accountStore.currentAccountId.value
        let id = targetId
        const { registry, mirrorError } = await backend.mutateAccounts((registry, keys) => {
            if (name !== null) id = allocateAccount(registry, keys, name)
            else findAccount(registry, id)
            if (id !== origin) registry.currentAccountId = id
            const entries: [string, any][] = Object.entries(content).map(([type, value]) => [`mona_account_${type}_${id}`, value])
            return { registry, entries }
        }, { scanKeys: name !== null, beforeWrite: check })
        importRevision++
        await publishRegistry(registry, id, true)
        if (mirrorError) throw mirrorError
        return id
    })
}

function nextTick() {
    return new Promise((resolve) => {
        setTimeout(resolve, 0)
    })
}

async function loadAccountData() {
    // console.log('start to load')
    // if (accountStore === null) {
    //     return
    // }
    loadingAccountData = true
    try {
        const id = accountStore.currentAccountId.value
        const artKey = `mona_account_artifacts_${id}`
        artifactStore.init(await backend.getItem(artKey))
        statGainCache.setInventory(id, toRaw(artifactStore.artifacts.value).values())
        const presetKey = `mona_account_presets_${id}`
        presetStore.init(await backend.getItem(presetKey))
        const kumiKey = `mona_account_kumi_${id}`
        kumiStore.init(await backend.getItem(kumiKey))
        useMiyousheStore().init(await backend.getItem(`mona_account_miyoushe_${id}`), await backend.getItem(`mona_account_comparison_settings_${id}`))
        connectSavedRolePresets()
        accountStore.reloadGeneration.value++
        await nextTick()
    } finally { loadingAccountData = false }
    // console.log('loaded')
}

export function addAccount(name: string) {
    return changeRegistry(async () => {
        await accountReady
        const { registry, mirrorError } = await backend.mutateAccounts((registry, keys) => {
            allocateAccount(registry, keys, name)
            return { registry }
        }, { scanKeys: true })
        await publishRegistry(registry)
        if (mirrorError) throw mirrorError
    })
}

export function changeAccount(id: number) {
    return changeRegistry(async () => {
        await accountReady
        await backend.allReady()
        const { registry, mirrorError } = await backend.mutateAccounts(registry => {
            findAccount(registry, id)
            registry.currentAccountId = id
            return { registry }
        })
        await publishRegistry(registry, id)
        if (mirrorError) throw mirrorError
    })
}

export function changeAccountName(id: number, name: string) {
    return changeRegistry(async () => {
        await accountReady
        const { registry, mirrorError } = await backend.mutateAccounts(registry => {
            findAccount(registry, id).name = name
            return { registry }
        })
        await publishRegistry(registry)
        if (mirrorError) throw mirrorError
    })
}

export function deleteAccount(id: number) {
    return changeRegistry(async () => {
        await accountReady
        const currentId = accountStore.currentAccountId.value
        if (id === currentId) return
        const { registry, mirrorError } = await backend.mutateAccounts((registry, keys) => {
            findAccount(registry, currentId)
            registry.lastAccountId = lastAllocatedAccountId(registry, keys)
            registry.allAccounts = registry.allAccounts.filter(account => account.id !== id)
            if (registry.currentAccountId === id) registry.currentAccountId = currentId
            return { registry, removals: keys.filter((key): key is string => accountOwnerId(key) === id) }
        }, { scanKeys: true, deletedId: id })
        await publishRegistry(registry)
        removeAccountDraft(id)
        statGainCache.remove(id)
        await calculationHistory.removeAccount(id)
        if (mirrorError) throw mirrorError
    })
}

export async function reload() {
    loadingAccountData = true
    try {
        const saved = await backend.getItem('mona_accounts') as AccountRegistry | null
        const registry = saved ?? await initBackendFromLocalStorage()
        await publishRegistry(registry, registry.currentAccountId, true)
    } finally { loadingAccountData = false }
}

async function initBackendFromLocalStorage() {
    const initialRegistry = { currentAccountId: 1, allAccounts: [{ id: 1, name: 'default' }], lastAccountId: 1 }
    const { registry, mirrorError } = await backend.mutateAccounts((registry, keys, initializing) => {
        const entries: [string, any][] = [['mona_meta', { version: VERSION_STORAGE }]]
        if (initializing) {
            registry.lastAccountId = lastAllocatedAccountId(registry, keys)
            const legacyKeys = [['artifacts', 'artifacts'], ['kumi2', 'kumi'], ['presets5', 'presets']]
            for (const [key, domain] of legacyKeys) {
                const storageKey = `mona_account_${domain}_1`
                if (keys.includes(storageKey)) continue
                const value = localStorage.getItem(key)
                entries.push([storageKey, value && JSON.parse(value)])
            }
        }
        return { registry, entries }
    }, { initialRegistry, scanKeys: true })
    if (mirrorError) throw mirrorError
    return registry
}

async function init_store() {
    if (accountProtection.blocked) {
        if (accountProtection.current) await reload()
        return
    }
    const metaData = await backend.getItem('mona_meta') as MonaMeta | null
    if (!metaData) await initBackendFromLocalStorage()
    if (!metaData || metaData.version === VERSION_STORAGE) await reload()
}

export const accountReady = init_store()

backend.on('cancelFileBackend', () => {
    accountStore.syncStatus.value = 'no sync'
})

function updateCurrentAccount(type: string, value: any) {
    if (loadingAccountData) {
        return
    }
    // console.log('update', type, loadingAccountData)
    const key = `mona_account_${type}_${accountStore.currentAccountId.value}`
    if (['miyoushe', 'presets', 'artifacts', 'kumi'].includes(type)) importRevision++
    if (type === 'miyoushe') backend.setSnapshot(key, captureRosterForStorage(value), 'local', true)
    else if (type === 'presets') backend.setSnapshot(key, JSON.parse(JSON.stringify(toRaw(value))), 'local', true)
    else backend.setItem(key, deepCopy(value))
    if (accountStore.syncStatus.value === 'synced') {
        accountStore.syncStatus.value = 'syncing'
        backend.allReady().then(() => accountStore.syncStatus.value = 'synced')
    }
}

watch(artifactWatchContent, value => {
    if (!loadingAccountData) statGainCache.setInventory(accountStore.currentAccountId.value, toRaw(artifactStore.artifacts.value).values())
    updateCurrentAccount('artifacts', value)
}, { deep: true })
watch(kumiWatchContent, value => updateCurrentAccount('kumi', value), { deep: true })
watch(presetWatchContent, value => updateCurrentAccount('presets', value), { deep: true })
watch(miyousheWatchContent, value => updateCurrentAccount('miyoushe', toRaw(value)), { deep: true })
watch(watchComparisonSettings, value => updateCurrentAccount('comparison_settings', value), { deep: true })

// Publish a downloaded profile only after its complete local transaction succeeds.
export function applyCloudAccount(id: number | null, name: string, entriesFor: (accountId: number) => [string, any][], beforeWrite: () => void) {
    return changeRegistry(async () => {
        await accountReady
        await backend.allReady()
        accountStore.applyingCloud.value = true
        loadingAccountData = true
        try {
            const { registry, mirrorError } = await backend.mutateAccounts((registry, keys) => {
                const accountId = id === null ? allocateAccount(registry, keys, name) : id
                if (id === null) {
                    registry.currentAccountId = accountId
                } else findAccount(registry, id).name = name
                return { registry, entries: entriesFor(accountId) }
            }, { scanKeys: id === null, source: 'cloud-profile', beforeWrite })
            const current = id === null ? registry.currentAccountId : accountStore.currentAccountId.value
            await publishRegistry(registry, current, id === null || current === id)
            if (mirrorError) throw mirrorError
        } finally { loadingAccountData = false; accountStore.applyingCloud.value = false }
    })
}
