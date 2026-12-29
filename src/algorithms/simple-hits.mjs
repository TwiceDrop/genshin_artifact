import { isNightsoul } from './single-artifact-effects.mjs'

// One ordinary, unconditional damage row per role. Conditional forms below
// replace the row before the shared baseline/search objective is constructed.
export const representativeHits = {
    AetherHydro: 10, LumineHydro: 10, ManekinaHydro: 9, Barbara: 4, Candace: 11,
    Furina: 12, KamisatoAyato: 9, Mona: 10, Neuvillette: 4, Nilou: 15,
    SangonomiyaKokomi: 8, Tartaglia: 24, Xingqiu: 17, Yelan: 13, Sigewinne: 17,
    Mualani: 13, Aino: 10, Dahlia: 11, Columbina: 9, Vodyanitsa: 11,
    AetherPyro: 10, LuminePyro: 10, ManekinaPyro: 9, Amber: 6, Bennett: 16,
    Dehya: 12, Diluc: 12, Durin: 19, HuTao: 7, Klee: 4, Lyney: 6, Thoma: 11,
    Xiangling: 16, Xinyan: 11, Yanfei: 6, Yoimiya: 0, Chevreuse: 11, Gaming: 9,
    Arlecchino: 0, Mavuika: 19, Nicole: 10,
    AetherCryo: 12, LumineCryo: 12, ManekinaCryo: 9, Aloy: 12, Charlotte: 11,
    Chongyun: 10, Diona: 10, Escoffier: 8, Eula: 17, Freminet: 18, Ganyu: 9,
    Kaeya: 10, KamisatoAyaka: 12, Layla: 9, Mika: 9, Qiqi: 17, Rosaria: 14,
    Shenhe: 10, Skirk: 9, Wriothesley: 4, Citlali: 10, Lohen: 20, Sandrone: 4,
    Odette: 14, Anastasya: 12,
    AetherElectro: 12, LumineElectro: 12, ManekinaElectro: 9, Beidou: 14,
    Cyno: 12, Dori: 9, Fischl: 10, Keqing: 18, KujouSara: 11, KukiShinobu: 12,
    Lisa: 12, RaidenShogun: 12, Razor: 0, YaeMiko: 9, Clorinde: 9, Sethos: 8,
    Ororon: 10, Iansan: 9, Varesa: 18, Ineffa: 9, Flins: 19, Alyosha: 12,
    Mitya: 7, Valeriy: 4, Danica: 18,
    AetherAnemo: 14, LumineAnemo: 14, ManekinaAnemo: 9, Faruzan: 11, Ifa: 7,
    Jahoda: 12, Jean: 9, KaedeharaKazuha: 20, Lynette: 14, Sayu: 23,
    ShikanoinHeizou: 16, Sucrose: 8, Varka: 14, Venti: 17, Wanderer: 0,
    Xiao: 13, Xianyun: 12, Chasca: 11, Lanyan: 8, YumemizukiMizuki: 8, Prune: 7, Vesna: 17,
    AetherGeo: 11, LumineGeo: 11, ManekinaGeo: 9, Albedo: 11, AratakiItto: 4,
    Gorou: 11, Ningguang: 1, Noelle: 0, Yunjin: 14, Zhongli: 14, Navia: 10,
    Chiori: 12, Kachina: 9, Xilonen: 12, Zibai: 15, Linnea: 10, Illuga: 10,
    AetherDendro: 11, LumineDendro: 11, ManekinaDendro: 9, Alhaitham: 12,
    Baizhu: 12, Collei: 9, Kaveh: 9, Nahida: 10, Tighnari: 6, Yaoyao: 9,
    Kirara: 14, Emilie: 9, Kinich: 9, Nefer: 9, Lauma: 8,
}

const physical = new Set(['Xinyan', 'Freminet', 'Eula', 'Razor'])
const background = new Set(['Furina', 'SangonomiyaKokomi', 'Xingqiu', 'Yelan', 'Aino', 'Columbina',
    'AetherPyro', 'LuminePyro', 'Thoma', 'Xiangling', 'Nicole', 'Durin', 'Odette', 'Escoffier', 'Layla', 'Rosaria',
    'AetherElectro', 'LumineElectro', 'Beidou', 'Fischl', 'KukiShinobu', 'YaeMiko', 'Ororon', 'Ineffa',
    'Alyosha', 'Lynette', 'Sayu', 'Venti', 'Albedo', 'Gorou', 'Chiori', 'Kachina', 'AetherDendro',
    'LumineDendro', 'Baizhu', 'Nahida', 'Yaoyao', 'Emilie'])
const normal = new Set(['KamisatoAyato', 'Mualani', 'Yoimiya', 'Arlecchino', 'Skirk', 'Wriothesley',
    'Cyno', 'Razor', 'Clorinde', 'Wanderer', 'Noelle'])
const charged = new Set(['Barbara', 'Neuvillette', 'Amber', 'HuTao', 'Klee', 'Lyney', 'Yanfei',
    'Ganyu', 'Sandrone', 'Sethos', 'Valeriy', 'Chasca', 'AratakiItto', 'Ningguang', 'Tighnari', 'Nefer'])
const plunging = new Set(['Xiao', 'Gaming', 'Xianyun', 'Varesa'])
const noAttack = new Set(['Candace', 'Furina', 'Neuvillette', 'Nilou', 'Yelan', 'Sigewinne', 'Mualani',
    'Columbina', 'Vodyanitsa', 'Albedo', 'Gorou', 'Kachina', 'Zibai', 'Linnea', 'Xilonen', 'Illuga'])

export function unlockedAt(character, level) {
    return character.level > level || (character.level === level && character.ascend)
}

export function selectHit(target, party, elements) {
    const { name, constellation: c } = target
    const { stellar, stellarSwirl } = party
    const has = type => elements.includes(type)
    const a1 = unlockedAt(target, 20)
    let index = representativeHits[name]
    let element = physical.has(name) ? 'Physical' : elements[0]
    let direct
    if (name === 'Nahida' && !['Pyro', 'Electro', 'Hydro'].some(has)) index = 8
    if (name === 'Klee' && !a1) index = 3
    if (name === 'YaeMiko' && c >= 2) index = 10
    if (name === 'Yanfei' && c >= 6) index = 7
    if (name === 'Chevreuse' && has('Electro')) index = 12
    if (name === 'Emilie' && has('Pyro')) index = 10
    if (name === 'Ororon' && a1 && (has('Hydro') || party.party.some(id => id !== name && isNightsoul(id)))) index = 11
    if (name === 'Flins') direct = 'direct_moonelectro'
    if (name === 'Zibai' || name === 'Linnea') direct = 'direct_mooncrystallize'
    if (has('Hydro')) {
        if (name === 'Ineffa' && a1) { index = 11; direct = 'direct_moonelectro' }
        if (name === 'Nefer' || name === 'Lauma') {
            index = name === 'Nefer' ? 11 : 9
            direct = 'direct_moonbloom'
        }
        if (name === 'Columbina') {
            const branch = ['Electro', 'Dendro', 'Geo'].findIndex(has)
            if (branch >= 0) {
                index = 10 + branch
                element = ['Electro', 'Dendro', 'Geo'][branch]
                direct = ['direct_moonelectro', 'direct_moonbloom', 'direct_mooncrystallize'][branch]
            }
        }
    }
    const conduct = { AetherCryo: 13, LumineCryo: 13, Sandrone: 5, Odette: 15, Anastasya: 13,
        Danica: 19, Mitya: 8, Qiqi: 19, Wriothesley: 13, Cyno: 11, YaeMiko: 14 }
    const swirl = { AetherCryo: 14, LumineCryo: 14, Sandrone: 18, Odette: 16, Anastasya: 13,
        Vesna: 17, YumemizukiMizuki: 14 }
    if (stellar && conduct[name] && (name !== 'YaeMiko' || a1)) {
        index = conduct[name]
        direct = 'direct_stellarconduct'
    } else if (stellarSwirl && swirl[name] && (name !== 'YumemizukiMizuki' || a1)) {
        index = swirl[name]
        direct = 'direct_stellarswirl'
    }
    return { index, element, direct, onField: !background.has(name),
        snapshotAttack: ['Xiangling', 'Fischl', 'Rosaria', 'Beidou'].includes(name),
        scalesWithAttack: !noAttack.has(name) && direct !== 'direct_moonbloom' }
}

// Talent tab and hit category differ for infused attacks and skill plunges.
export function hitKind(name, row) {
    if (name === 'Ororon' && row.index === 11) return 'passive'
    if (normal.has(name) && !(name === 'Cyno' && row.index === 11)) return 'normal'
    if (charged.has(name)) return 'charged'
    if (plunging.has(name)) return 'plunging'
    return row.group === 3 ? 'burst' : 'skill'
}
