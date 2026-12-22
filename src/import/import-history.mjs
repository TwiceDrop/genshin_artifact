import { artifactImportContext } from './level-zero-match.cjs'

const clone = value => value === undefined ? null : JSON.parse(JSON.stringify(value))
const equal = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null)
const keyed = (items, key) => Object.fromEntries((items || []).map(item => [key(item), item]))
const historyKey = row => `${row.key}/${row.id}`

// Capture before the synchronous mutation. Only changed records are persisted.
export function captureImportState(data, presets, inventory) {
    return clone({ entries: keyed(data.entries, e => e.key), snapshots: data.snapshots || {},
        ownership: data.uidArtifactIds || {}, history: keyed(data.artifactComparison?.history, historyKey),
        presets, artifacts: Object.fromEntries(inventory), selectedUid: data.selectedUid || '' })
}

/**
 * @param {object} options
 * @param {string} options.source
 * @param {string[]} options.uids
 * @param {import('../types/kumi').KumiItem[]} [options.groupsBefore]
 * @param {import('../types/kumi').KumiItem[]} [options.groupsAfter]
 */
export function appendImportRecord(data, before, presets, inventory, options) {
    const { source, uids, groupsBefore, groupsAfter } = options
    const after = captureImportState(data, presets, inventory), changes = {}
    const domains = ['entries', 'snapshots', 'ownership', 'history', 'presets', 'artifacts']
    if (groupsAfter) {
        before = { ...before, groups: keyed(groupsBefore, item => item.id) }
        after.groups = keyed(groupsAfter, item => item.id)
        domains.push('groups')
    }
    for (const domain of domains) {
        changes[domain] = []
        for (const key of new Set([...Object.keys(before[domain]), ...Object.keys(after[domain])])) {
            if (!equal(before[domain][key], after[domain][key])) changes[domain].push({ key, before: clone(before[domain][key]), after: clone(after[domain][key]) })
        }
    }
    const record = { id: crypto.randomUUID(), time: new Date().toISOString(), source, uids: [...new Set(uids.map(String))],
        status: 'active', characters: changes.entries.length, added: changes.artifacts.filter(c => !c.before).length,
        changes, selectedBefore: before.selectedUid, selectedAfter: after.selectedUid }
    return { ...data, importRecords: [record, ...(data.importRecords || [])] }
}

// Compare-and-restore: later user edits are never overwritten by an import undo.
export function undoImportRecord(id, { data, presets, inventory, deletePreset, removeArtifact, restoreArtifact, updateArtifact, groups, tasks, extraArtifactIds = [] }) {
    const records = data.importRecords || [], index = records.findIndex(r => r.id === id), record = records[index]
    if (!record || record.status !== 'active') throw new Error('该导入记录已撤销或不存在')
    // A Mona warehouse import applies to the local account, independent of its UID bindings.
    if (records.slice(0, index).some(r => r.status === 'active' &&
        (!r.uids.length || !record.uids.length || r.uids.some(uid => record.uids.includes(uid))))) {
        throw new Error('此 UID 之后还有导入记录，请先撤销该 UID 较新的导入，再撤销这一条')
    }
    const state = captureImportState(data, presets, inventory)
    let retained = 0
    for (const domain of ['entries', 'snapshots', 'ownership', 'history', 'presets']) {
        for (const change of record.changes[domain]) {
            if (!equal(state[domain][change.key], change.after)) { retained++; continue }
            if (change.before === null) delete state[domain][change.key]
            else state[domain][change.key] = clone(change.before)
        }
    }
    // A directory and its children must be restored together. Keep subsequent edits and their references intact.
    let restoredGroups
    if (record.changes.groups?.length) {
        const current = keyed(groups, item => item.id)
        if (record.changes.groups.every(change => equal(current[change.key], change.after))) {
            for (const change of record.changes.groups) {
                if (change.before === null) delete current[change.key]
                else current[change.key] = clone(change.before)
            }
            restoredGroups = Object.values(current)
        } else retained++
    }
    const restoredData = { ...data,
        entries: Object.values(state.entries), snapshots: state.snapshots, uidArtifactIds: state.ownership,
        artifactComparison: { ...data.artifactComparison, history: Object.values(state.history) },
    }
    const { protectedIds: referenced } = artifactImportContext(state.presets, restoredGroups ?? groups ?? [], restoredData, tasks)
    for (const id of extraArtifactIds) referenced.add(id)
    for (const ids of Object.values(state.ownership)) for (const id of ids) referenced.add(id)
    const deletions = [], restorations = []
    for (const change of record.changes.artifacts) {
        const key = Number(change.key)
        if (change.before !== null) {
            if (equal(inventory.get(key), change.after)) restorations.push([key, clone(change.before)])
            else retained++
            continue
        }
        if (!inventory.has(key)) continue
        if (referenced.has(key) || !equal(inventory.get(key), change.after)) { retained++; continue }
        deletions.push(key)
    }
    for (const change of record.changes.presets) {
        if (equal(presets[change.key], state.presets[change.key])) continue
        const value = state.presets[change.key]
        // Preserve the archived timestamp so a previous import can still compare its entire entry.
        if (value) presets[change.key] = value
        else deletePreset(change.key)
    }
    for (const [id, artifact] of restorations) {
        if (!inventory.has(id)) {
            restoreArtifact(artifact)
            continue
        }
        updateArtifact(id, artifact)
        // updateArtifact merges fields. Undo must also remove metadata introduced by this import.
        for (const field of ['unactivatedTags', 'good', 'equip']) {
            if (!Object.hasOwn(artifact, field)) delete inventory.get(id)[field]
        }
    }
    for (const id of deletions) removeArtifact(id)
    return { removed: deletions.length, retained, groups: restoredGroups, data: { ...restoredData,
        selectedUid: data.selectedUid === record.selectedAfter ? record.selectedBefore : data.selectedUid,
        importRecords: records.map(r => r.id === id ? { ...r, status: 'undone', undoneAt: new Date().toISOString(), retained } : r) } }
}
