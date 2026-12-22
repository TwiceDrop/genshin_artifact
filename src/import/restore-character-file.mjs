import { goodCharacterRow, goodRosterSnapshot, prepareGoodGear, validateGoodRoster } from '@/import/good-roster.mjs'
import { convertGoodArtifacts } from '@/import/good'
import characters from '@/assets/_gen_character'
import weapons from '@/assets/_gen_weapon'
import artifacts from '@/assets/_gen_artifact'
import { targetFunctionData as targets } from '@targetFunction'
import { saveGameSnapshot, savePreparedSnapshot } from '@/import/save-game-snapshot.mjs'
import { uidImportSession } from './uid-import-session'
import { existingRosterKey } from './uid-import-review.mjs'
import { useMiyousheStore } from '@/store/pinia/miyoushe'
import locale from '@/i18n/generated/zh-cn.json'
import { recordUsage } from '@/usage-stats/index.mjs'
import { mergePresetArtifacts, presetArtifacts } from '@/import/preset-artifacts.mjs'
import { importRolePresets, isRolePresetFile } from './role-presets.js'
import { isWarehouseFile } from './warehouse-file.js'

async function restoreGood(file, store, source, session, dialogs) {
    let uid = validateGoodRoster(file)
    session.check()
    try {
        if (!uid) {
            const input = await dialogs.prompt('导入到原神 UID', '导入 GOOD v3', {
                inputValue: store.selectedUid.value || '', inputPattern: /^\d{8,10}$/, inputErrorMessage: '请输入 8 至 10 位原神 UID',
            })
            uid = input.value
            session.check()
        }
        const gear = prepareGoodGear(file, convertGoodArtifacts)
        return await savePreparedSnapshot(uid, async draft => {
            const traveler = await travelerForGood(file, uid, draft.roster.data.value.entries, dialogs)
            return goodRosterSnapshot(file, uid, { traveler, chooseRole: session.chooseGoodRole, catalog: { characters, weapons, artifacts, locale },
                data: draft.roster.data.value, presets: draft.presets.presets.value, inventory: draft.inventory.artifacts.value,
                gear })
        }, source, session, file.artifacts == null, gear.warehouse)
    } catch (e) {
        if (e === 'cancel' || e === 'close') return
        throw e
    }
}

async function travelerForGood(file, uid, entries, dialogs) {
    if (!file.characters.some(c => goodCharacterRow(c)?.key === 'Traveler')) return
    const saved = entries.find(e => e.uid === uid && [10000005, 10000007].includes(e.id))
    if (saved) return saved.id === 10000005 ? 'Aether' : 'Lumine'
    const input = await dialogs.prompt('此 UID 的旅行者是空还是荧？', '导入 GOOD v3', {
        inputPattern: /^(空|荧)$/, inputErrorMessage: '请输入空或荧',
    })
    return input.value === '空' ? 'Aether' : 'Lumine'
}

export async function restoreCharacterFile(file, accountId, checkAccount, dialogs) {
    const store = useMiyousheStore()
    const session = uidImportSession(accountId, checkAccount, dialogs)
    const save = snapshot => saveGameSnapshot(snapshot, file.name, session)
    if (file.size > 50 * 1024 * 1024) throw new Error('文件超过 50 MB')
    const raw = JSON.parse(await file.text())
    if (isRolePresetFile(raw)) {
        const groups = new Map()
        for (const entry of raw) {
            const keys = [entry.item.miyousheKey, entry.rosterKey, entry.manualRoleKey].filter(Boolean)
            const ids = new Set(keys.map(key => key.split(':')[0]))
            if (ids.size > 1) throw new Error('预设的角色 UID 与归属 UID 不一致')
            const uid = [...ids][0] || ''
            if (!groups.has(uid)) groups.set(uid, [])
            groups.get(uid).push(entry)
        }
        // Validate every account's attachments before committing the first account.
        const batches = [...groups].sort(([a], [b]) => Number(!!a) - Number(!!b))
            .map(([uid, list]) => ({ uid, list, pieces: presetArtifacts(list, { artifacts }) }))
        for (const { uid, list, pieces } of batches) await session.run(uid, file.name, draft => {
            const data = draft.roster.data.value
            // Restore game equipment before the additional builds for this UID.
            const worn = new Set(list.filter(e => e.item.miyousheKey).flatMap(e => e.item.artifactIds || []))
            const equipped = [], extras = []
            for (const piece of pieces) {
                if (worn.has(piece.id)) equipped.push(piece)
                else extras.push(piece)
            }
            const mapping = new Map()
            for (const batch of [equipped, extras]) {
                if (!batch.length) continue
                for (const [source, local] of mergePresetArtifacts(uid || data.boundUid, batch, draft)) {
                    mapping.set(source, local)
                }
            }
            if (uid && mapping.size) {
                const owned = data.uidArtifactIds ??= {}
                owned[uid] = [...new Set([...(owned[uid] || []), ...mapping.values()])]
            }
            const resolve = key => existingRosterKey(key, data.entries)
            const entries = list.map(e => ({ ...e, rosterKey: resolve(e.rosterKey), manualRoleKey: resolve(e.manualRoleKey),
                item: { ...e.item, miyousheKey: resolve(e.item.miyousheKey),
                    ...(e.artifacts && { artifactIds: e.item.artifactIds.map(id => id === -1 ? -1 : mapping.get(id)) }) } }))
            importRolePresets(entries, draft.roster, draft.presets, true, draft.inventory.artifacts.value)
            return { presets: list.length }
        })
        recordUsage('action.uid-data-restore')
        return { presets: raw.length }
    }
    if (isWarehouseFile(raw)) {
        session.check()
        return { warehouseFile: raw }
    }
    if (raw?.format === 'GOOD') {
        const result = await restoreGood(raw, store, file.name, session, dialogs)
        if (result) recordUsage('action.uid-data-restore')
        return result
    }
    const snapshots = Array.isArray(raw) ? raw : [raw]
    if (snapshots.length > 10) throw new Error('单次最多恢复 10 个 UID')
    let result
    for (const snapshot of snapshots) result = await save(snapshot)
    recordUsage('action.uid-data-restore')
    return result
}
