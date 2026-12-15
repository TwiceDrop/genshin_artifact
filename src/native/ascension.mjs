import { nativeEnabled, nativeRequest } from './client.mjs'

// Snapshot conversion is synchronous. Resolve the public growth table once
// before conversion and leave the saved import and its transaction untouched.
export async function prepareAscensionInference(loadLegacy, request = nativeRequest) {
    let bases
    if (nativeEnabled()) {
        const table = await request({ operation: 'ascension_hp' })
        bases = c => {
            const values = table[c.name]?.[c.level]
            if (!values) {
                const field = c.name + '.' + c.level
                const reason = 'missing ascension HP'
                throw Object.assign(new Error('[ascension_hp] ' + field + ' ' + reason), { stage: 'ascension_hp', field, reason })
            }
            return values
        }
    } else {
        const mona = await loadLegacy()
        bases = (c, w) => [false, true].map(ascend => mona.CommonInterface.get_attribute({
            character: { ...c, ascend }, weapon: w, artifacts: [], buffs: [], artifact_config: null,
        }).hp['角色基础生命'])
    }
    return (c, w, hp) => {
        if (!Number.isFinite(hp)) return undefined
        const values = bases(c, w)
        const errors = values.map(n => Math.abs(n - hp))
        if (Math.min(...errors) > 3 || Math.abs(values[0] - values[1]) < 1) return undefined
        return errors[1] < errors[0]
    }
}
