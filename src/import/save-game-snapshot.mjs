import characters from '@/assets/_gen_character'
import weapons from '@/assets/_gen_weapon'
import artifacts from '@/assets/_gen_artifact'
import targets from '@/assets/_gen_tf'
import locale from '@/i18n/generated/zh-cn.json'
import { createMysConverter } from '@/import/miyoushe.mjs'
import { useMiyousheStore } from '@/store/pinia/miyoushe'
import { mergeUidWarehouse } from './uid-warehouse.mjs'
import { wornArtifactIds } from './roster-equipment.mjs'
import { useMona } from '@/wasm/mona'

export function saveGameSnapshot(snapshot, source, session, preserveEquipped = false) {
    return savePreparedSnapshot(String(snapshot.role.uid), () => snapshot, source, session, preserveEquipped)
}

export async function savePreparedSnapshot(uid, build, source, session, preserveEquipped = false, warehouse = []) {
    const mona = await useMona()
    session.check()
    const converter = createMysConverter({ characters, weapons, artifacts, targets, locale,
        inferAscend(c, w, hp) {
            if (!Number.isFinite(hp)) return undefined
            const values = [false, true].map(ascend => mona.CommonInterface.get_attribute({ character: { ...c, ascend }, weapon: w, artifacts: [], buffs: [], artifact_config: null }).hp['角色基础生命'])
            const errors = values.map(n => Math.abs(n - hp))
            if (Math.min(...errors) > 3 || Math.abs(values[0] - values[1]) < 1) return undefined
            return errors[1] < errors[0]
        },
    })
    return session.run(uid, source, async draft => {
        const snapshot = await build(draft)
        session.check()
        const result = useMiyousheStore().importSnapshot(snapshot, converter, source, preserveEquipped, draft)
        result.added += mergeUidWarehouse(uid, warehouse, draft).added
        if (snapshot.source === 'good' && !preserveEquipped) {
            // A character scan may cover only part of the roster. Use the final IDs after the player's review.
            const wearers = new Map()
            for (const row of draft.roster.data.value.entries) {
                if (!Object.hasOwn(result.equipment, row.key)) continue
                const key = row.gender ? 'Traveler' : draft.presets.presets.value[row.presetName].item.character.name
                wearers.set(row.key, key)
            }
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
