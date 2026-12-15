import characters from '../src/assets/_gen_character.js'
import buffs from '../src/assets/_gen_buff.js'

const moonsign = new Set([
    'Aino', 'Columbina', 'Flins', 'Illuga', 'Ineffa', 'Jahoda', 'Lauma', 'Linnea', 'Nefer', 'Zibai',
])
// Native character BUFF IDs begin with the owner ID. The two generic Traveler
// passives have no source element unless the caller supplies a specific owner.
const characterIds = Object.keys(characters).sort((a, b) => b.length - a.length)
const buffOwners = new Map(Object.values(buffs).filter(buff => buff.genre === 'Character')
    .map(buff => [buff.name, characterIds.find(id => buff.name.startsWith(id))]))

export const MOONLIGHT_SETS = Object.freeze(['SpinMoonSerenade', 'RealmMirrorNight'])

export function buffSourceCharacters(activeBuffs, linkedSources = []) {
    const owners = new Map(linkedSources.map(source => [source.sourceId, source.characterName]))
    return new Set(activeBuffs.map(buff =>
        owners.get(buff.source_id) ?? buff.source_character ?? buffOwners.get(buff.source_buff ?? buff.name)))
}

export function moonLevelOverride(activeBuffs) {
    for (const buff of activeBuffs) {
        if (buff.lock || !MOONLIGHT_SETS.includes(buff.name)) continue
        const params = buff.config?.[buff.name]
        if (params?.effect_active === false || params?.mode == null) continue
        // Legacy mode zero disabled only the teammate's mastery, not the wearer's crit.
        if (params.rate !== undefined && params.mode === 0) continue
        return params.mode
    }
}

export function moonLevelFor(character, sources) {
    return Math.min(2, [...new Set([character, ...sources])].filter(name => moonsign.has(name)).length)
}
