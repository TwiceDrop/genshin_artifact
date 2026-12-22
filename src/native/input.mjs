// Preserve saved presets verbatim. Only the fields used by the calculator
// cross the native bridge, after the page resolves ownership and teammate buffs.
export const nativeInfusion = value => value === 'None' ? null : value

export function nativeArtifact({ id, slot, level, star, set_name, main_stat, sub_stats }) {
    return { id, slot, level, star, set_name, main_stat, sub_stats }
}

export function nativeBuffSource({ source, source_effect, source_id, source_character }) {
    return source_effect ?? source_id ?? source_character ?? source
}

function nativeBuff(buff) {
    const { name, config, lock, recipient } = buff
    return {
        name, config, lock, recipient,
        source: nativeBuffSource(buff),
    }
}

export function nativeCharacter({ name, level, ascend, constellation, skill1, skill2, skill3, params, resonated_elements }) {
    const value = { name, level, ascend, constellation, skill1, skill2, skill3, params }
    if (resonated_elements !== undefined) value.resonated_elements = resonated_elements
    return value
}

export function nativeWeapon({ name, level, ascend, refine, params }) {
    return { name, level, ascend, refine, params }
}

export function panelTotals({ hp, atk, def, elemental_mastery, recharge, critical, critical_damage }) {
    return { hp, atk, def, elemental_mastery, recharge, critical, critical_damage }
}

export function nativeInput(input) {
    const { character, weapon, artifacts, buffs, enemy, team_effects } = input
    const value = {
        character: nativeCharacter(character),
        weapon: nativeWeapon(weapon),
        artifacts: artifacts.map(nativeArtifact),
        buffs: buffs.map(nativeBuff),
        artifact_config: input.artifact_config ?? input.artifacts_config,
        enemy,
        team_effects: team_effects && {
            recipient_on_field: team_effects.recipient_on_field,
            on_field: team_effects.on_field,
        },
    }
    // Hand-entered fixed panels must never be mistaken for a fresh candidate.
    // The native decoder reports unsupported context fields explicitly.
    for (const key of ['single_hit_context', 'ordinary_bloom_context', 'lunar_crystallize_context',
        'direct_lunar_context', 'lunar_electro_context', 'direct_stellar_context', 'stellar_swirl_context']) {
        if (input[key] != null) value[key] = input[key]
    }
    return value
}
