import backend from './backend'
import { ref } from 'vue'
import type { DslLibraryEntry } from '@/types/dsl-library'

export const dslLibraryKey = (accountId: number) => `mona_account_dsl_library_${accountId}`

export async function listDslEntries(accountId: number): Promise<DslLibraryEntry[]> {
    return await backend.getItem(dslLibraryKey(accountId)) ?? []
}

export function saveDslEntry(accountId: number, entry: DslLibraryEntry, existing: boolean, canWrite?: () => boolean) {
    return backend.updateAccountItem<DslLibraryEntry[]>(accountId, dslLibraryKey(accountId), data => {
        if (canWrite && !canWrite()) return undefined
        const entries = data ?? []
        const index = entries.findIndex(item => item.id === entry.id)
        if (index < 0 && existing) return undefined
        if (index < 0) return [...entries, entry]
        return entries.map((item, position) => position === index ? entry : item)
    })
}

export function removeDslEntry(accountId: number, id: string) {
    return backend.updateAccountItem<DslLibraryEntry[]>(accountId, dslLibraryKey(accountId), entries => (entries ?? []).filter(item => item.id !== id))
}

export const distributedDslRevision = ref(0)

export function updateDistributedDslEntries(accountId: number, service: string, revisions: Map<string, number>,
    incoming: DslLibraryEntry[], guard: { isCurrent: () => boolean; checkService: () => Promise<boolean> }) {
    return backend.updateAccountItem<DslLibraryEntry[]>(accountId, dslLibraryKey(accountId), value => {
        if (!guard.isCurrent()) return undefined
        const entries = value ?? []
        const fromCatalog = (entry: DslLibraryEntry) => revisions.has(entry.character) && entry.distribution?.service === service
        if (entries.some(entry => fromCatalog(entry) && entry.distribution!.revision > revisions.get(entry.character)!)) return undefined
        return [...entries.filter(entry => !fromCatalog(entry)), ...incoming]
    }, guard.checkService)
}
