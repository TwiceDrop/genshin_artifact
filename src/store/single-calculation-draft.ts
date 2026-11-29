export const singleDraftKey = (account: number) => `mona_account_single_calculation_draft_${account}`

const retiredAccountKey = (account: number) => `mona_retired_account_${account}`

export function isDraftAccountRetired(account: number) {
    return localStorage.getItem(retiredAccountKey(account)) !== null
}

export function removeAccountDraft(account: number) {
    localStorage.setItem(retiredAccountKey(account), '1')
    localStorage.removeItem(singleDraftKey(account))
}
