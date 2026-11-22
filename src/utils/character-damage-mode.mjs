import {isAnastasyaHitAvailable} from './anastasya-damage-state.mjs'

function isDanicaHitAvailable(index, {form, radiance, order}, constellation) {
    if (index <= 8) return form === 0
    if (index === 10 || index === 12) return form === 1
    if (index === 13) return form === 1 || (form === 2 && constellation >= 4)
    if (index === 11 || (index >= 14 && index <= 17)) return form === 2
    if (index === 19 || index === 22) return radiance
    // Ordered Clean is the hit that enters Sweeper form.
    if (index === 23) return form === 2 && constellation >= 2 && order
    return true
}

function isMityaHitAvailable(index, {core_mode, beacons}, constellation) {
    if (index === 7 || index === 8) return core_mode === 2 && beacons > 0
    if (index === 11 || index === 12) return core_mode === 1
    if (index === 13) return core_mode === 1 && beacons > 0
    if (index === 15) return core_mode !== 0 && constellation >= 4
    return true
}

export const characterDamageModes = {
    Anastasya: {field: 'protection', preferredHits: [0, 12, 14], available: isAnastasyaHitAvailable},
    Danica: {field: 'form', preferredHits: [0, 10, 11], available: isDanicaHitAvailable},
    Mitya: {field: 'core_mode', preferredHits: [0, 11, 7], available: isMityaHitAvailable},
}
