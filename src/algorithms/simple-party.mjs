import characters from '../assets/_gen_character.js'
import { moonLevelFor } from '../../beta-data/moonsign.mjs'
import { isNightsoul, isMagus, enablesStellarConduct, enablesStellarSwirl } from './single-artifact-effects.mjs'

export const swirlElements = ['Pyro', 'Hydro', 'Cryo', 'Electro']

// Burst costs from talent tables (genshin-db 5.2.17). Fighting Spirit and Serpent’s Subtlety cost no energy.
export const energy = {
    Mavuika: 0, Skirk: 0,
    Albedo: 40, Aloy: 40, Amber: 40, Chongyun: 40, Diluc: 40, Keqing: 40, Layla: 40, Ningguang: 40,
    ShikanoinHeizou: 40, Tighnari: 40, Zhongli: 40,
    Aino: 50, Anastasya: 50, Chiori: 50, Emilie: 50, Nahida: 50,
    AetherAnemo: 60, AetherCryo: 60, AetherGeo: 60, Arlecchino: 60, Bennett: 60, Candace: 60, Chasca: 60,
    Chevreuse: 60, Citlali: 60, Clorinde: 60, Collei: 60, Columbina: 60, Dahlia: 60, Danica: 60,
    Escoffier: 60, Fischl: 60, Freminet: 60, Furina: 60, Gaming: 60, Ganyu: 60, HuTao: 60, Ifa: 60,
    Illuga: 60, Ineffa: 60, KaedeharaKazuha: 60, Kaeya: 60, Kirara: 60, Klee: 60, KukiShinobu: 60, Lanyan: 60,
    Lauma: 60, Linnea: 60, Lohen: 60, LumineAnemo: 60, LumineCryo: 60, LumineGeo: 60, Lyney: 60,
    ManekinaAnemo: 60, ManekinaCryo: 60, ManekinaDendro: 60, ManekinaElectro: 60, ManekinaGeo: 60,
    ManekinaHydro: 60, ManekinaPyro: 60, Mitya: 60, Mona: 60, Mualani: 60, Navia: 60, Nefer: 60, Nicole: 60,
    Noelle: 60, Odette: 60, Ororon: 60, Rosaria: 60, Sandrone: 60, Sethos: 60, Tartaglia: 60, Valeriy: 60,
    Varka: 60, Venti: 60, Vesna: 60, Vodyanitsa: 60, Wanderer: 60, Wriothesley: 60, Xilonen: 60, Xinyan: 60,
    Yoimiya: 60, YumemizukiMizuki: 60, Yunjin: 60, Zibai: 60,
    AetherPyro: 70, Alhaitham: 70, Alyosha: 70, AratakiItto: 70, Dehya: 70, Durin: 70, Iansan: 70, Jahoda: 70,
    Kachina: 70, Kinich: 70, LuminePyro: 70, Lynette: 70, Mika: 70, Neuvillette: 70, Nilou: 70, Prune: 70,
    SangonomiyaKokomi: 70, Sigewinne: 70, Varesa: 70, Xianyun: 70, Xiao: 70, Yelan: 70,
    AetherDendro: 80, AetherElectro: 80, AetherHydro: 80, Baizhu: 80, Barbara: 80, Beidou: 80, Charlotte: 80,
    Cyno: 80, Diona: 80, Dori: 80, Eula: 80, Faruzan: 80, Flins: 80, Gorou: 80, Jean: 80, KamisatoAyaka: 80,
    KamisatoAyato: 80, Kaveh: 80, KujouSara: 80, Lisa: 80, LumineDendro: 80, LumineElectro: 80,
    LumineHydro: 80, Qiqi: 80, Razor: 80, Sayu: 80, Shenhe: 80, Sucrose: 80, Thoma: 80, Xiangling: 80,
    Xingqiu: 80, Yanfei: 80, Yaoyao: 80,
    RaidenShogun: 90, YaeMiko: 90,
}

// A hit and a support trigger may use different reactions in the same scene.
export function hitReaction(hit, elements) {
    if (hit === 'Pyro' && elements.has('Hydro') || hit === 'Hydro' && elements.has('Pyro')) return 'vaporize'
    if (hit === 'Pyro' && elements.has('Cryo') ||
        hit === 'Cryo' && elements.has('Pyro') && !elements.has('Hydro')) return 'melt'
    if (!elements.has('Hydro')) {
        if (hit === 'Electro' && elements.has('Dendro')) return 'aggravate'
        if (hit === 'Dendro' && elements.has('Electro')) return 'spread'
    }
    return 'normal'
}

export function reactsWith(wearer, other) {
    if (wearer === other) return false
    if (wearer === 'Anemo' || wearer === 'Geo') return swirlElements.includes(other)
    if (wearer === 'Dendro' || other === 'Dendro') {
        return ['Pyro', 'Hydro', 'Electro'].includes(wearer === 'Dendro' ? other : wearer)
    }
    return swirlElements.includes(wearer) && swirlElements.includes(other)
}

// Only the current roster is assumed to supply these actions. A supporting
// character may cast on field before the selected hit without staying on field.
const shields = new Set(['Zhongli', 'Layla', 'Diona', 'Citlali', 'Ineffa', 'Kirara', 'Noelle', 'Thoma',
    'Baizhu', 'Dahlia', 'Lanyan', 'Xinyan', 'Nicole', 'Valeriy'])
const healing = new Set(['Bennett', 'Escoffier', 'Vodyanitsa', 'Barbara', 'Xilonen', 'Sigewinne', 'SangonomiyaKokomi',
    'Baizhu', 'Charlotte', 'Chevreuse', 'Diona', 'Dori', 'Jean', 'KukiShinobu', 'Mika', 'Noelle', 'Qiqi', 'Sayu',
    'Xianyun', 'Yaoyao', 'Ifa', 'Jahoda', 'Iansan', 'YumemizukiMizuki', 'Linnea', 'Alyosha'])
const recurring = new Set(['Zhongli', 'Layla', 'Escoffier', 'Vodyanitsa', 'Xiangling', 'Fischl',
    'RaidenShogun', 'Mavuika', 'SangonomiyaKokomi', 'Furina', 'Nahida', 'YaeMiko', 'Albedo', 'Chiori', 'Dehya',
    'KukiShinobu', 'Yaoyao', 'Emilie', 'Columbina', 'Ineffa', 'Kachina', 'Nilou', 'Qiqi', 'Mona', 'Lauma',
    'Citlali', 'Linnea', 'Charlotte', 'Odette', 'AetherPyro', 'LuminePyro'])

export function partyFacts(party, elements) {
    const has = el => elements.includes(el)
    const samples = elements.filter(el => swirlElements.includes(el)).length
    const canHeal = name => healing.has(name) && (name !== 'Xilonen' || samples >= 2)
    const shield = party.some(name => shields.has(name)) || has('Geo') && elements.some(e => swirlElements.includes(e))
    const stellar = has('Cryo') && has('Electro') && party.some(enablesStellarConduct)
    const stellarSwirl = has('Cryo') && has('Anemo') && party.some(enablesStellarSwirl)
    return { party, shield, stellar, stellarSwirl, healer: party.some(canHeal),
        moon: moonLevelFor(party[0], party.slice(1)), magic: party.filter(isMagus).length >= 2 }
}

export function wearerFacts(name, scene) {
    const { party, elements, element: hit } = scene
    const target = name === scene.character.name
    const element = characters[name].element
    const others = party.filter(id => id !== name)
    const same = others.filter(id => characters[id].element === element).length
    const partner = elements.find(other => reactsWith(element, other) && (element === hit || other === hit))
    const scroll = partner ? [element, partner] : []
    const canReact = elements.some(other => reactsWith(element, other))
    return { name, target, element, others, same, different: others.length - same, canReact, scroll,
        zeroEnergy: energy[name] === 0,
        night: isNightsoul(name), magus: isMagus(name), createsShield: shields.has(name),
        heals: healing.has(name) && (name !== 'Xilonen' || elements.filter(el => swirlElements.includes(el)).length >= 2), sustained: recurring.has(name), front: target && scene.onField,
        charged: target && scene.kind === 'charged', normal: target && scene.kind === 'normal',
        skill: target && scene.kind === 'skill', burst: target && scene.kind === 'burst' }
}

export function scrollConfig({ scroll, night }) {
    return { elements: scroll, rate1: Number(scroll.length > 0), rate2: Number(scroll.length > 0 && night) }
}
