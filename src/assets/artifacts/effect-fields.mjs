// Keep the original fields for serialized configurations and WASM, not for player input.
/** @param {any[]} fields */
export function artifactEffectFields(fields) {
    if (!fields.some(field => field.name === 'moon_reaction_bonus')) return fields
    return fields.filter(field => field.name !== 'moon_reaction_bonus').map(field =>
        field.name === 'moon_state' ? {...field, type: 'option', options: ['无', '初辉', '满辉']} : field)
}
