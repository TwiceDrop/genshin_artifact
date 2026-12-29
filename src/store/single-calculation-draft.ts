export const singleDraftKey = (account: number) => `mona_account_single_calculation_draft_${account}`

const retiredAccountKey = (account: number) => `mona_retired_account_${account}`

export function isDraftAccountRetired(account: number) {
    return localStorage.getItem(retiredAccountKey(account)) !== null
}

// Normal progress keeps its original account-wide slot. A transferred calculation
// and its return point travel together and can only be opened for the same UID.
type Progress<T> = { path: string, draft: T }
type StoredProgress<T> = Partial<Progress<T>> & { transfers?: Record<string, Progress<T>> }

function readProgress<T>(account: number): StoredProgress<T> {
    const stored = localStorage.getItem(singleDraftKey(account))
    return stored ? JSON.parse(stored) : {}
}

export function readSingleDraft<T>(account: number, uid: string) {
    const saved = readProgress<T>(account)
    return saved.transfers?.[uid] ?? (saved.draft ? { path: saved.path, draft: saved.draft } : null)
}

export function saveSingleDraft<T extends { previousProfessional?: unknown }>(account: number, uid: string, progress: Progress<T>) {
    const saved = readProgress<T>(account)
    if (progress.draft.previousProfessional) {
        saved.transfers ??= {}
        if (saved.draft && JSON.stringify(saved.draft) === JSON.stringify(progress.draft.previousProfessional)) {
            // Move only the actual return point. An unrelated local draft stays in place.
            delete saved.path
            delete saved.draft
        }
        saved.transfers[uid] = progress
    } else {
        if (saved.transfers) delete saved.transfers[uid]
        Object.assign(saved, progress)
    }
    localStorage.setItem(singleDraftKey(account), JSON.stringify(saved))
}

export function discardSingleDraft(account: number, uid: string) {
    const saved = readProgress(account)
    if (saved.transfers?.[uid]) delete saved.transfers[uid]
    else {
        delete saved.path
        delete saved.draft
    }
    const key = singleDraftKey(account)
    if (saved.draft || (saved.transfers && Object.keys(saved.transfers).length)) localStorage.setItem(key, JSON.stringify(saved))
    else localStorage.removeItem(key)
}

// A draft owns its preset and equipment. Only the candidate list lives in history.
export function detachDraftHistory(account: number, removed: number[]) {
    const key = singleDraftKey(account)
    const stored = localStorage.getItem(key)
    if (!stored) return
    const saved = JSON.parse(stored)
    let changed = false
    const drafts = [saved.draft, ...Object.values<any>(saved.transfers || {}).map(entry => entry.draft)]
    for (const draft of drafts.flatMap(d => [d, d?.previousProfessional])) {
        if (draft && removed.includes(draft.historyId)) {
            draft.historyId = null
            changed = true
        }
    }
    if (changed) localStorage.setItem(key, JSON.stringify(saved))
}

export function removeAccountDraft(account: number) {
    localStorage.setItem(retiredAccountKey(account), '1')
    localStorage.removeItem(singleDraftKey(account))
}
