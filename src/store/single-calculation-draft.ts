export const singleDraftKey = (account: number) => `mona_account_single_calculation_draft_${account}`

const retiredAccountKey = (account: number) => `mona_retired_account_${account}`

export function isDraftAccountRetired(account: number) {
    return localStorage.getItem(retiredAccountKey(account)) !== null
}

// A draft owns its preset and equipment. Only the candidate list lives in history.
export function detachDraftHistory(account: number, removed: number[]) {
    const key = singleDraftKey(account)
    const stored = localStorage.getItem(key)
    if (!stored) return
    const saved = JSON.parse(stored)
    if (!removed.includes(saved.draft.historyId)) return
    saved.draft.historyId = null
    localStorage.setItem(key, JSON.stringify(saved))
}

export function removeAccountDraft(account: number) {
    localStorage.setItem(retiredAccountKey(account), '1')
    localStorage.removeItem(singleDraftKey(account))
}
