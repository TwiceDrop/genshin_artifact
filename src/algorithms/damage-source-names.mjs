import artifacts from '../assets/_gen_artifact.js'
import characters from '../assets/_gen_character.js'
import weapons from '../assets/_gen_weapon.js'
import buffs from '../assets/_gen_buff.js'
import { nativeBuffSource } from '../native/input.mjs'

const artifactSources = Object.fromEntries(Object.values(artifacts).flatMap(set =>
    [0, 2, 4].map(count => [set.name2 + (count || ''), {index: set.nameLocale, count}])
))
const buffAliases = {
    'Traveler.resonance': 'TravelerElements',
    'Alyosha.precision': 'AlyoshaHunterPrecision',
    'Anastasya.MercyBurst': 'AnastasyaMercyBurst',
    'Anastasya.stellar': 'AnastasyaBlessing',
    'Danica.GuardBurst': 'DanicaGuardBurst',
    'Danica.stellar': 'DanicaBlessing',
    'Mitya.stellar': 'MityaStellarBlessing',
    'Vesna.stellar': 'VesnaTalent1',
    'Geo resonance': 'ResonanceGeo2',
    'Hydro resonance': 'ResonanceHydro2',
}
const effectNames = {
    base: '基础属性', E: '元素战技', Burst: '元素爆发',
    A1: '突破天赋一', A4: '突破天赋二',
    C1: '一命', C2: '二命', C3: '三命', C4: '四命', C5: '五命', C6: '六命',
    initial_moon: '初辉', full_moon: '满辉',
}
const teamSources = {
    'Millennial Movement': '千年的大乐章', Royal: '宗室系列武器',
    resonance: '元素共鸣', radiance: '辉映', omen: '星异',
    superconduct: '超导', overload: '超载', 'team.healing': '队伍治疗',
}

export function damageSourceName(name, ta, entries = []) {
    // Older team grants can share one source ID across several effects.
    const linked = entries.filter(entry => nativeBuffSource(entry) === name)
    if (linked.length > 1 && characters[linked[0].source_character]) {
        return ta(characters[linked[0].source_character].nameLocale)
    }
    if (linked.length === 1 && buffs[linked[0].name]) return ta(buffs[linked[0].name].nameLocale)
    if (Object.hasOwn(teamSources, name)) return teamSources[name]
    if (Object.hasOwn(buffAliases, name)) return ta(buffs[buffAliases[name]].nameLocale)
    const [owner, effect, extra] = name.split('.')
    const character = characters[owner === 'CryoTraveler' ? 'AetherCryo' : owner]
    if (character && effect && extra === undefined) {
        const key = name === 'Alyosha.stellar' ? 'stellar_conduct_state' : effect
        const field = character.config?.find(item => item.name === key)
        const title = field ? ta(field.title) : effectNames[key]
        if (title) return `${owner === 'CryoTraveler' ? '旅行者·冰' : ta(character.nameLocale)}·${title}`
    }
    const source = artifactSources[name]
    if (source?.count) return `${ta(source.index)}${source.count}件套`
    const index = source?.index ?? buffs[name]?.nameLocale ?? characters[name]?.nameLocale ?? weapons[name]?.nameLocale
    return index === undefined ? name : ta(index)
}
