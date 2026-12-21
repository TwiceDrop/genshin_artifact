import characters from '@/assets/_gen_character'
import weapons from '@/assets/_gen_weapon'
import artifacts from '@/assets/_gen_artifact'
import { targetFunctionData as targets } from '@targetFunction'
import locale from '@/i18n/generated/zh-cn.json'
import { createMysConverter } from '@/import/miyoushe.mjs'
import { useMiyousheStore } from '@/store/pinia/miyoushe'
import { mergeUidWarehouse } from './uid-warehouse.mjs'
import { wornArtifactIds } from './roster-equipment.mjs'
import { prepareAscensionInference } from '@/native/ascension.mjs'

export function saveGameSnapshot(snapshot, source, session, preserveEquipped = false) {
    return savePreparedSnapshot(String(snapshot.role.uid), () => snapshot, source, session, preserveEquipped)
}

export async function savePreparedSnapshot(uid, build, source, session, preserveEquipped = false, warehouse = []) {
    const inferAscend = await prepareAscensionInference()
    session.check()
    const converter = createMysConverter({ characters, weapons, artifacts, targets, locale, inferAscend })
    return session.run(uid, source, async draft => {
        let snapshot = await build(draft)
        session.check()
        if (session.askTalents && Array.isArray(snapshot?.characters) && snapshot.characters.length <= 300) {
            const rows = []
            for (const raw of snapshot.characters) {
                rows.push(await converter.prepareTalents(raw,session.askTalents))
                session.check()
            }
            snapshot = {...snapshot,characters:rows}
        }
        const result = useMiyousheStore().importSnapshot(snapshot, converter, source, preserveEquipped, draft)
        if (snapshot.source === 'good' && !preserveEquipped) {
            // A character scan may cover only part of the roster. Use the final IDs after the player's review.
            const wearers = new Map()
            const equippedIds = new Map()
            for (const row of draft.roster.data.value.entries) {
                if (!Object.hasOwn(result.equipment, row.key)) continue
                const key = row.gender ? 'Traveler' : draft.presets.presets.value[row.presetName].item.character.name
                wearers.set(row.key, key)
                equippedIds.set(key, result.equipment[row.key])
            }
            result.added += mergeUidWarehouse(uid, warehouse, draft, false, { equippedIds }).added
            draft.updateKumi = kumi => {
                const equipped = new Map()
                for (const row of draft.roster.data.value.entries) {
                    if (!wearers.has(row.key)) continue
                    const ids = wornArtifactIds(row, draft.presets.presets.value).map(id => id >= 0 ? id : null)
                    if (ids.length) equipped.set(wearers.get(row.key), { title: row.label, ids })
                }
                kumi.syncImportSets('good:' + uid, equipped, { partial: false, backup: false })
            }
        }
        return result
    })
}
