import {useI18n} from '@/i18n/i18n'
import {showCalculationNotice} from '@/store/calculation-history'
import {exportRolePresets} from '@/import/role-presets'
import {downloadString} from '@/utils/common'

export async function exportAllPresets() {
    const {t} = useI18n()
    try { await downloadString(JSON.stringify(exportRolePresets()), 'application/json', t('misc.preset')) }
    catch (error: any) { showCalculationNotice('error', error.message) }
}
