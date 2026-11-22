// Older presets stored the stage (0/1/2) on Danica or on the weapon.
export function torrentsSettings(params, characterStage) {
    const stage = characterStage ?? params?.torrents
    return {
        standard_active: params?.standard_active ?? (stage > 0),
        stellar_hit: params?.stellar_hit ?? (stage === 2),
    }
}
