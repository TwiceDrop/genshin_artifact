import characters from '../assets/_gen_character.js'
import {buffSourceCharacters, moonLevelFor} from '../../beta-data/moonsign.mjs'

const nightsoul = new Set([
    'Kachina', 'Mualani', 'Kinich', 'Xilonen', 'Chasca', 'Ororon', 'Citlali', 'Mavuika',
    'Iansan', 'Varesa', 'Ifa', 'AetherPyro', 'LuminePyro',
])
const hexerei = new Set([
    'Albedo', 'Durin', 'Fischl', 'Klee', 'Lohen', 'Mona', 'Nicole', 'Prune',
    'Razor', 'Sucrose', 'Varka', 'Venti',
])
const aubadeWearers = new Set(['Columbina', 'Ineffa', 'Linnea'])
const plungeWearers = new Set(['Varesa', 'Xiao', 'Gaming', 'Xianyun'])
const troupeWearers = new Set(['Fischl', 'Furina', 'YaeMiko'])
const whimsyWearers = new Set(['Arlecchino', 'Clorinde'])
const huskWearers = new Set([
    'Albedo', 'AratakiItto', 'Chiori', 'Gorou', 'Illuga', 'Kachina',
    'Linnea', 'Noelle', 'Xilonen', 'Yunjin', 'Zibai',
])
const conductEnablers = new Set(['AetherCryo', 'Anastasya', 'Danica', 'LumineCryo', 'Mitya', 'Odette', 'Sandrone'])
const swirlEnablers = new Set(['AetherCryo', 'Anastasya', 'LumineCryo', 'Odette', 'Sandrone', 'Vesna'])
const directStellar = new Set([...conductEnablers, ...swirlEnablers,
    'Cyno', 'Qiqi', 'Wriothesley', 'YaeMiko', 'YumemizukiMizuki'])
const fieldElements = ['None', 'Electro', 'Pyro', 'Cryo', 'Dendro', 'Geo', 'Anemo', 'Hydro']

export const isNightsoul = name => nightsoul.has(name)
export const isMagus = name => hexerei.has(name)
export const enablesStellarSwirl = name => swirlEnablers.has(name)
export const enablesStellarConduct = name => conductEnablers.has(name)

export function singleSearchArtifactConfig(manual, character, activeBuffs, linkedSources = []) {
    return partyArtifactConfig(manual, character, buffSourceCharacters(activeBuffs, linkedSources))
}

// A party that enables a stellar reaction still needs a wearer who can trigger it.
export function stellarSetTriggers(character, party, partyElements) {
    const element = characters[character].element
    const superconduct = (element === 'Electro' && partyElements.has('Cryo'))
        || (element === 'Cryo' && partyElements.has('Electro'))
    const stellarConduct = superconduct && party.some(enablesStellarConduct)
    const stellarSwirl = element === 'Anemo' && partyElements.has('Cryo') && party.some(enablesStellarSwirl)
    return { superconduct, stellarSwirl, furnace: directStellar.has(character) || stellarConduct || stellarSwirl }
}

export function partyArtifactConfig(manual, character, sourceCharacters) {
    const element = characters[character].element
    const sourceElements = new Set([...sourceCharacters].map(name => characters[name]?.element))
    const teammateElements = [...sourceCharacters]
        .filter(name => name !== character && characters[name]?.element)
        .map(name => characters[name].element)
    const sameElementCount = teammateElements.filter(teammate => teammate === element).length
    const differentElementCount = teammateElements.length - sameElementCount
    const partyElements = new Set([element, ...sourceElements])
    const moonLevel = moonLevelFor(character, sourceCharacters)
    const night = Number(nightsoul.has(character))
    const magic = hexerei.has(character)
    const secretArts = magic && [...sourceCharacters].some(name => name !== character && hexerei.has(name))
    const hunterActive = character === 'Neuvillette' || character === 'Wriothesley' || sourceCharacters.has('Furina')
    const naviaCoverage = Number(character === 'Navia')
    const { superconduct, stellarSwirl, furnace } = stellarSetTriggers(character, [character, ...sourceCharacters], partyElements)

    return {
        ...manual,
        config_viridescent_venerer: {...manual.config_viridescent_venerer, rate: Number(element === 'Anemo'),
            ...(stellarSwirl && {element: 'Cryo'})},
        config_crimson_witch_of_flames: {level: 1.5},
        config_thundersoother: {rate: Number(partyElements.has('Electro'))},
        config_lavawalker: {rate: Number(partyElements.has('Pyro'))},
        config_noblesse_oblige: {rate: 1},
        config_archaic_petra: {...manual.config_archaic_petra, rate: Number(element === 'Geo')},
        ...(character === 'KamisatoAyaka' && {config_blizzard_strayer: {critical_bonus: 0.4}}),
        config_heart_of_depth: {rate: 1},
        config_tenacity_of_the_millelith: {rate: 1},
        ...(character === 'Eula' && {config_pale_flame: {avg_level: 2, full_rate: 1}}),
        ...(character === 'Yoimiya' && {config_shimenawas_reminiscence: {rate: 1}}),
        ...(huskWearers.has(character) && {config_husk_of_opulent_dreams: {level: 4}}),
        ...(character === 'Xiao' && {config_vermillion_hereafter: {rate_q: 1, stack: 4}}),
        config_deepwood_memories: {rate: Number(element === 'Dendro')},
        config_gilded_dreams: {
            same_count: Math.min(3, sameElementCount), diff_count: Math.min(3, differentElementCount),
            rate: Number(teammateElements.length > 0),
        },
        config_marechaussee_hunter: {stack: hunterActive ? 3 : 0},
        config_golden_troupe: {rate: Number(troupeWearers.has(character))},
        config_nighttime_whispers_in_the_echoing_woods: {rate1: naviaCoverage, rate2: naviaCoverage},
        config_fragment_of_harmonic_whimsy: {level: whimsyWearers.has(character) ? 3 : 0},
        config_unfinished_reverie: {rate: Number(partyElements.has('Pyro') && partyElements.has('Dendro'))},
        ...(plungeWearers.has(character) && {config_long_nights_oath: {level: 5}}),
        ...(character === 'Skirk' && {config_finale_of_the_deep_galleries: {rate1: 1, rate2: 1}}),
        // The kernel activates these independently for each four-piece candidate.
        config_realm_mirror_night: {moon_state: moonLevel, moon_reaction_bonus: Number(moonLevel > 0)},
        config_spin_moon_serenade: {moon_state: moonLevel, moon_reaction_bonus: Number(moonLevel > 0)},
        config_aubade_of_morningstar_and_moon: {rate: Number(aubadeWearers.has(character)), is_ascendant_gleam: moonLevel === 2},
        config_a_day_carved_from_rising_winds: {rate: 1, is_completed_witch_homework: magic},
        config_obsidian_codex: {set2_rate: night, set4_rate: night},
        config_heavens_gift: {rate: Number(magic), is_completed_witch_homework: magic,
            is_secret_arts: secretArts, on_field_element: magic ? fieldElements.indexOf(element) : 0},
        config_disenchantment_in_deep_shadow: {rate: Number(superconduct)},
        config_epochal_advent: {rate: 1},
        config_scarlet_proof: {rate: Number(stellarSwirl)},
        config_heart_of_the_furnace: {rate: Number(furnace)},
    }
}
