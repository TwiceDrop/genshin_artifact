import { deepCopy } from "@util/common"
import { upgradeCharacterConfig } from "@util/character"
import { upgradeWeaponConfig } from "@util/weapon"
import { upgradeTargetFunctionConfig } from "@util/targetFunction"
import { upgradeArtifactConfig } from "@util/artifacts"
import { convertArtifactName, convertArtifactStatName } from "@util/converter"
import {moveLegacyWeaponSettings, splitLegacyHonors} from './preset-workflow.mjs'

export function checkImportFormat(obj) {
    if (!Array.isArray(obj)) {
        return false
    }

    return true
}

export function upgradePresetItem(item) {
    let temp = deepCopy(item)
    moveLegacyWeaponSettings(temp)
    splitLegacyHonors(temp.character.params?.Anastasya, 'Cryo')

    const characterName = item.character.name
    temp.character.params = upgradeCharacterConfig(characterName, temp.character.params)

    const weaponName = item.weapon.name
    temp.weapon.params = upgradeWeaponConfig(weaponName, temp.weapon.params)

    const targetFunctionName = item.targetFunction.name
    temp.targetFunction.params = upgradeTargetFunctionConfig(targetFunctionName, temp.targetFunction.params)
    if (temp.artifactConfig) {
        temp.artifactConfig = upgradeArtifactConfig(temp.artifactConfig)
    }

    // console.log(temp)

    return temp
}

export function artifactSetNamesToConstraintSetMode(setNames, types = newArtifactSetTypes()) {
    const names = (setNames ?? []).map(convertArtifactName)
    const {four, pairs} = types
    const loose = types.loose && !names.length
    // Preserve the fast paths when the selection describes a single old mode.
    if (four && pairs && loose) return 'Any'
    if (four && names.length === 1) return {Set4: names[0]}
    if (!four && pairs && names.length === 2) return {Set22: names}
    return {Selection: {names, four, pairs, loose}}
}

export function newArtifactSetTypes() {
    return {four: true, pairs: true, loose: true}
}

export function artifactSetSelectionError(mode) {
    const types = mode?.Selection
    return types && !types.four && !types.pairs && !types.loose
        ? '请在计算设置页面选择计算的套装要求' : ''
}

// Saved presets can share an inventory item. Group shared slots by the
// exact set of wearers so that a three-way conflict is reported only once.
export function teamPresetConflicts(members, inventory) {
    /** @type {Map<string, {roles: number[], slots: number[]}>} */
    const groups = new Map()
    for (let slot = 0; slot < 5; slot++) {
        const owners = new Map()
        members.forEach(({ artifactIds }, role) => {
            const id = artifactIds?.[slot]
            if (id == null || id === -1 || !inventory.has(id)) return
            if (!owners.has(id)) owners.set(id, [])
            owners.get(id).push(role)
        })
        for (const roles of owners.values()) {
            if (roles.length < 2) continue
            const key = roles.join(',')
            if (!groups.has(key)) groups.set(key, { roles, slots: [] })
            groups.get(key).slots.push(slot)
        }
    }
    return [...groups.values()]
}

export function convertPresetToWasmInterface(item) {
    let wasm = {}

    wasm.character = item.character
    wasm.weapon = item.weapon
    wasm.target_function = item.targetFunction

    if (item.constraint) {
        wasm.constraint = {
            set_mode: artifactSetNamesToConstraintSetMode(item.constraint.setNames, item.constraint.setTypes),
            recharge_min: item.constraint.minRecharge ?? 1,
            em_min: item.constraint.minElementalMastery ?? 0,
            crit_min: item.constraint.minCritical ?? 0,
            crit_damage_min: item.constraint.minCriticalDamage ?? 0
        }
    } else {
        wasm.constraint = null
    }

    if (item.artifactEffectMode === "custom") {
        wasm.artifact_config = item.artifactConfig
    }
    wasm.buffs = item.buffs ?? []

    if (item.algorithm) {
        wasm.algorithm = item.algorithm
    } else {
        wasm.algorithm = "AStar"
    }

    if (item.filter) {
        wasm.filter = {}
        if (item.filter.sandMainStats) {
            wasm.filter.sand_main_stat = item.filter.sandMainStats.map(x => convertArtifactStatName(x))
        }
        if (item.filter.gobletMainStats) {
            wasm.filter.goblet_main_stat = item.filter.gobletMainStats.map(x => convertArtifactStatName(x))
        }
        if (item.filter.headMainStats) {
            wasm.filter.head_main_stat = item.filter.headMainStats.map(x => convertArtifactStatName(x))
        }
    }

    return wasm
}
