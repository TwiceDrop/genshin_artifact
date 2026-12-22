// Read existing v1 backups without restoring the retired transfer/export workflow.
import { existingRosterKey } from './uid-import-review.mjs'
import { snapshotSourceName } from './miyoushe.mjs'
import { inspectPresetFields, mergePresetArtifacts, validateArtifact, validateArtifacts } from './preset-artifacts.mjs'

const fail = text => { throw new Error(`UID 数据包：${text}`) }

export function validateUidPackage(pack, catalog) {
    if (pack?.format !== 'mona-uid' || pack.version !== 1 || !/^\d{8,10}$/.test(pack.uid)) fail('格式或版本不支持')
    if (!Array.isArray(pack.characters) || pack.characters.length > 300 ||
        !Array.isArray(pack.history) || pack.history.length > 15000) fail('数据数量异常')
    const integer = (n, min, max) => Number.isInteger(n) && n >= min && n <= max
    const artifactIds = validateArtifacts(pack.artifacts, catalog)
    const keys = new Set()
    for (const { entry, preset } of pack.characters) {
        if (!entry || String(entry.uid) !== pack.uid || !entry.key?.startsWith(pack.uid + ':') || keys.has(entry.key)) fail('角色 UID 不匹配或重复')
        keys.add(entry.key)
        for (const a of entry.equippedArtifacts || []) validateArtifact(a, catalog)
        if (!preset) continue
        const c = preset.character, w = preset.weapon, t = preset.targetFunction
        if (!c || !Object.hasOwn(catalog.characters, c.name) || !w || !Object.hasOwn(catalog.weapons, w.name) ||
            catalog.characters[c.name].weapon !== catalog.weapons[w.name].type) fail('角色或武器未适配')
        if (!integer(c.level, 1, 100) || !integer(c.constellation, 0, 6) ||
            ![c.skill1, c.skill2, c.skill3].every(n => integer(n, 0, 14)) ||
            !integer(w.level, 1, 90) || !integer(w.refine, 1, 5)) fail('角色养成数值无效')
        if (!t || !Object.hasOwn(catalog.targets,t.name)) fail('目标函数未适配')
        for (const ids of [entry.artifactIds, preset.artifactIds]) {
            if (ids && (!Array.isArray(ids) || ids.length !== 5 || ids.some(id => id !== -1 && !artifactIds.has(id))))
                fail('角色引用了缺失的装备')
        }
    }
    for (const row of pack.history) {
        if (!keys.has(row.key) || !Array.isArray(row.items) || row.items.length !== 5) fail('对比历史归属无效')
        for (const a of row.items) if (a) validateArtifact(a, catalog)
    }
    const snapshot = pack.snapshot
    if (snapshot && (String(snapshot.role?.uid) !== pack.uid || snapshot.version !== 1 ||
        !['miyoushe', 'hoyolab', 'enka', 'good', 'screenshot'].includes(snapshot.source) ||
        !Array.isArray(snapshot.characters))) fail('原始快照 UID 不匹配')
    inspectPresetFields(pack)
}

export function importUidPackage(pack, draft) {
    const { roster, presets, inventory } = draft
    const data = roster.data.value
    const resolve = key => existingRosterKey(key, data.entries)
    const before = inventory.artifacts.value.size
    const mapping = mergePresetArtifacts(pack.uid, pack.artifacts, draft)
    const added = inventory.artifacts.value.size - before
    const mapIds = ids => ids.map(id => id === -1 ? -1 : mapping.get(id) ?? -1)
    const imported = pack.characters.map(({ entry, preset }) => {
        const key = resolve(entry.key)
        const row = { ...entry, key, uid: pack.uid, artifactIds: mapIds(entry.artifactIds || [-1, -1, -1, -1, -1]) }
        if (preset) {
            const existing = Object.values(presets.presets.value).find(p => p.item.miyousheKey === key)
            const label = `${snapshotSourceName(pack.snapshot?.source)} ${pack.uid} · ${entry.label}`
            let name = existing?.name || label
            for (let n = 2; !existing && presets.getPreset(name); n++) name = `${label} (${n})`
            presets.addOrOverwrite(name, { ...preset, name, miyousheKey: key,
                artifactIds: preset.artifactIds ? mapIds(preset.artifactIds) : row.artifactIds })
            row.presetName = name
        }
        return row
    })
    const importedKeys = new Set(imported.map(e => e.key))
    const history = [...(data.artifactComparison?.history || [])]
    for (const raw of pack.history) {
        const key = resolve(raw.key)
        if (history.some(h => h.id === raw.id && h.key === key)) continue
        history.push({ ...raw, key, items: raw.items.map(a => a ? { ...a, id: mapping.get(a.id) ?? -1 } : null) })
    }
    roster.data.value = { ...data, selectedUid: pack.uid,
        uidArtifactIds: { ...data.uidArtifactIds, [pack.uid]: [...new Set([...(data.uidArtifactIds?.[pack.uid] || []), ...mapping.values()])] },
        snapshots: { ...data.snapshots, ...(pack.snapshot ? { [pack.uid]: pack.snapshot } : {}) },
        entries: [...data.entries.filter(e => !importedKeys.has(e.key)), ...imported],
        artifactComparison: { ...data.artifactComparison, history } }
    return { added, reused: pack.artifacts.length - added, imported: imported.length }
}
