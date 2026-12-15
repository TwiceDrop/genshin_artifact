import { shallowRef, watch } from 'vue'
import { nativeRequest, nativeEnabled } from '../../native/client.mjs'
import { nativeRotation } from '../../wasm/native-team.mjs'
import { characterPackages } from '../../../beta-data/team-engine/character-packages.mjs'
import { defaultTeamCharacter } from '../../../beta-data/team-dps-character-rules.mjs'
import { hasSelections } from './native-axis.mjs'

// Use the existing preview weapon and empty artifact slots. Snapshot editor
// values before awaiting device IPC.
export function previewRequest(axis, characters, override) {
    const members = axis.members.map(({ character }, i) => {
        const current = characters?.[i] ?? defaultTeamCharacter(character)
        return override ? { ...current, constellation:override[i] } : current
    })
    const rotation = nativeRotation(axis,members,[true])
    const profiles = rotation.characters.map(character => ({
        character, artifacts:[], buffs:[], artifact_config:{},
        weapon:{ name:characterPackages[character.name].previewWeapon, level:1, ascend:false, refine:1, params:'NoConfig' },
        enemy:{ level:100 },
    }))
    return JSON.parse(JSON.stringify({ operation:'team_preview', team:{ rotation,profiles } }))
}

export function useNativePreview(read) {
    const preview = shallowRef(null)
    const error = shallowRef('')
    watch(read, ([axis, characters, override], _, cleanup) => {
        preview.value=null
        error.value=''
        if (!hasSelections(axis)) return
        if (!nativeEnabled()) {
            error.value = '[native] team_dps.axis.selections requires the native kernel'
            return
        }
        const task = new AbortController()
        const timer = setTimeout(async () => {
            try {
                const options = { signal:task.signal }
                const request = previewRequest(axis,characters)
                const result = await nativeRequest(request,options)
                if (task.signal.aborted) return
                if (override?.some((co,i) => co !== request.team.rotation.characters[i].constellation)) {
                    // The constellation dropdown controls buff windows only.
                    const buffs = await nativeRequest(previewRequest(axis,characters,override),options)
                    result.windows = buffs.windows
                }
                if (!task.signal.aborted) preview.value=result
            } catch (reason) {
                if (!task.signal.aborted) { console.error(reason); error.value=reason.message }
            }
        },50)
        cleanup(() => { clearTimeout(timer); task.abort() })
    },{ deep:true, immediate:true })
    return {preview,error}
}
