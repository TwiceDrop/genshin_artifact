import { shallowRef } from 'vue'
import { positions } from '@/constants/artifact'
import { useMiyousheStore } from '@/store/pinia/miyoushe'
import { mergeMonaWarehouse } from '@/utils/artifacts'
import { artifactImportContext } from './level-zero-match.cjs'
import { convertGoodWarehouse } from './good'
import { uidImportSession } from './uid-import-session'
import { mergeUidWarehouse } from './uid-warehouse.mjs'
import { useAccountStore } from '@/store/pinia/account'
import backend from '@/store/backend'
import { loadTeamDpsTasks } from '../../beta-data/team-dps-library.mjs'
import { undoImportRecord } from './import-history.mjs'

/** @type {import('vue').ShallowRef<{ file: unknown, accountId: number, reloadGeneration: number } | null>} */
export const pendingWarehouseImport = shallowRef(null)

export function isWarehouseFile(file) {
    if (file?.format === 'GOOD') {
        const characters = file.characters
        return Array.isArray(file.artifacts) && (characters == null || Array.isArray(characters) && characters.length === 0)
    }
    return file?.format !== 'mona-uid' && positions.some(position => Array.isArray(file?.[position]))
}

export async function importWarehouseFile(file, removeUnseen, backup, dialogs) {
    const session = uidImportSession(useAccountStore().currentAccountId.value, undefined, dialogs)
    if (file?.format !== 'GOOD') {
        return session.run('', '霜月工坊 JSON', async draft => {
            const tasks = await loadTeamDpsTasks(backend, draft.targetId)
            const kumi = draft.editGroups()
            return mergeMonaWarehouse(file, removeUnseen, backup, draft.inventory, kumi, () =>
                artifactImportContext(draft.presets.presets.value, kumi.kumi.value, draft.roster.data.value, tasks))
        }, true)
    }
    const { artifacts, failures, wearers } = convertGoodWarehouse(file)
    const pieces = Object.values(artifacts).flat()
    const uid = file.metadata?.uid ?? (await dialogs.prompt('导入到原神 UID', '导入 GOOD 圣遗物', {
        inputValue: useMiyousheStore().selectedUid.value || '', inputPattern: /^\d{8,10}$/, inputErrorMessage: '请输入 8 至 10 位原神 UID'
    })).value
    const result = await session.run(String(uid), 'GOOD 圣遗物', async draft => {
        const clean = removeUnseen && failures.length === 0
        if (clean && draft.targetId !== null) draft.tasks = await loadTeamDpsTasks(backend, draft.targetId)
        return mergeUidWarehouse(String(uid), pieces, draft, clean, { wearers, backup, complete: failures.length === 0 })
    })
    if (!failures.length) return result
    console.warn('GOOD 圣遗物', failures)
    return { ...result, warning: `已导入 ${pieces.length} 件圣遗物，跳过 ${failures.length} 件无法识别的圣遗物。` }
}

export function undoWarehouseImport(id) {
    const accountId = useAccountStore().currentAccountId.value
    return uidImportSession(accountId).run('', '', async draft => {
        const { roster, inventory, presets, groups } = draft
        const tasks = await loadTeamDpsTasks(backend, accountId)
        const undone = undoImportRecord(id, {
            data: roster.data.value, presets: presets.presets.value, inventory: inventory.artifacts.value,
            deletePreset: presets.deletePreset, removeArtifact: inventory.removeArtifact,
            restoreArtifact: inventory.restoreArtifact, updateArtifact: inventory.updateArtifact, groups, tasks,
        })
        if (undone.groups) draft.editGroups().init(undone.groups)
        roster.data.value = undone.data
        return { removed: undone.removed, retained: undone.retained }
    }, false)
}
