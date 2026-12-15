import { ref, shallowRef } from 'vue'
import { usesPrimaryTime } from '../../beta-data/team-engine/action-timing.mjs'
import { defaultTeamCharacter } from '../../beta-data/team-dps-character-rules.mjs'
import { useNativePreview } from '../../src/pages/TeamOptimizationPage/native-preview.mjs'
import * as axisEditor from '../../src/pages/TeamOptimizationPage/native-axis.mjs'

// Editor tests run the Vue setup in a VM with imports stripped. Supply the
// navigation and sharing collaborators for tests that only exercise local edits.
export const teamEditorEnvironment = {
    ...axisEditor, nativeEnabled: () => false, useNativePreview,
    shallowRef, usesPrimaryTime, defaultTeamCharacter,
    navigator: { userAgent: '' },
    useRouter: () => ({}),
    useRoute: () => ({ path:'/team-optimization', query:{} }),
    useAxisSharing: () => ({ open:ref(false), close() {}, entryStatus: () => '' }),
    shareLoginReturn: { draft: null },
    useMiyousheStore: () => ({ selectedUid:ref('') }),
    showCalculationNotice() {},
    onActivated() {}, onDeactivated() {}, setInterval: () => 1, clearInterval() {},
}
