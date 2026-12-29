import { nativeRequest } from './client.mjs'

const baseWeapon = ({ name, level, ascend }) => ({ name, level, ascend })
function equipment({ character, weapon, artifacts }) {
    const { name, level, ascend, constellation } = character
    return {
        character: { name, level, ascend, constellation },
        weapon: { ...baseWeapon(weapon), refine: weapon.refine },
        artifacts: artifacts.map(({set_name, star, level, main_stat, sub_stats}) =>
            ({set_name, star, level, main_stat: [...main_stat], sub_stats: sub_stats.map(row => [...row])})),
    }
}

export function createNativeRoster(request) {
    const run = (query, options) => request({ operation: 'roster', query }, options)
    const composition = rows => Object.fromEntries(rows.map(([key, entries]) => [key, Object.fromEntries(entries)]))
    return {
        nativeBuildTotals(input, builds, options) {
            return run({ kind: 'build_totals', builds: builds.map(artifacts => equipment({...input, artifacts})) }, options)
        },
        async nativeRoster(gear, { sources, ...options } = {}) {
            return composition(await run({ kind: 'panel', equipment: equipment(gear), sources }, options))
        },
        async nativeExportPanel(gear, options) {
            return composition(await run({ kind: 'export', equipment: equipment(gear) }, options))
        },
        nativeWeaponStats(weapons, options) {
            return run({ kind: 'weapons', weapons: weapons.map(baseWeapon) }, options)
        },
        nativeCompareRolls(gear, observed, options) {
            const targets = Object.fromEntries(Object.entries(observed).map(([key, value]) =>
                [key, value == null || value === '' ? null : Number(value)]))
            return run({ kind: 'compare', equipment: equipment(gear), targets }, options)
        },
    }
}

export const { nativeRoster, nativeBuildTotals, nativeExportPanel, nativeWeaponStats, nativeCompareRolls } = createNativeRoster(nativeRequest)
