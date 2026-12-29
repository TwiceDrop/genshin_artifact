import { moonLevelFor } from '../../beta-data/moonsign.mjs'
import { energy } from './simple-weapon-effects.mjs'
import { isMagus, isNightsoul } from './single-artifact-effects.mjs'
import { swirlElements } from './simple-party.mjs'
import { unlockedAt } from './simple-hits.mjs'
import { fanfare, illugaPartyCount, rescueEssentials } from './simple-character-state.mjs'

const em = { em: 'elemental_mastery' }
const atk = { atk: 'atk' }
const hp = { hp: 'hp' }
const defense = { def: 'def' }

// Homework and Revelations unlock at level 70, independently of the party's
// Hexerei count and Polestar Field. Use the same recipient rules for self hits.
export function witchEffects(source, { character, element, elements, onField, entry, stellar }, add) {
    const { name, constellation: c } = source
    const self = name === character.name
    const unlocked = source.level >= 70
    const reaction = entry.reaction
    const direct = reaction.startsWith('direct_')
    switch (name) {
        case 'Mona':
            if (c >= 1 && ['vaporize', 'direct_moonelectro', 'direct_mooncrystallize'].includes(reaction)) {
                add('MonaC1', { off_field: unlocked && !onField })
            }
            break
        case 'Venti':
            if (unlocked && c >= 4 && (self || onField) && element === 'Anemo' && !direct) add('VentiTalentFreedom')
            break
        case 'YaeMiko':
            if (!unlocked) break
            // In sustained combat her own turrets trigger Superconduct on Cryo.
            // The legacy C1 flag enables this buff without changing the party's reaction.
            if (c >= 1 && elements.includes('Cryo') &&
                (reaction === 'direct_stellarconduct' || !direct && element === 'Electro')) {
                add('YaeMikoC1', { effect_active: true, stellar_conduct: true })
            }
            // The native self passive already applies the turret tier during radiance.
            if (c >= 2 && (self ? !stellar : onField)) add('YaeMikoC2', { sakura_level: 4 })
            break
    }
}

// Choose the source, recipient and trigger here. The existing native BUFF
// definitions own their coefficients. No off-field inheritance by default.
export function supportEffects({ name, character }, scene, add) {
    witchEffects(character, scene, add)
    const { element: hit, elements, character: target, onField, magic, scalesWithAttack, kind, entry } = scene
    const { reaction } = entry
    const c = character.constellation
    const a1 = unlockedAt(character, 20)
    const a4 = unlockedAt(character, 60)
    const role = elements[0]
    const has = type => elements.includes(type)
    const count = (...types) => elements.filter(e => types.includes(e)).length
    const full = scene.moon === 2
    const lunar = reaction.startsWith('direct_moon')
    const direct = reaction.startsWith('direct_')
    const magus = isMagus(target.name)
    const attack = ['normal', 'charged', 'plunging'].includes(kind)
    const physical = hit === 'Physical'
    const swirlable = swirlElements.includes(hit)
    const infusion = elements.some(e => swirlElements.includes(e))
    const highHp = target.name !== 'HuTao'
    const frontAttack = scalesWithAttack && (onField || scene.snapshotAttack)
    switch (name) {
        case 'Furina':
            if (!direct) add('FurinaQ', { fanfare_value: fanfare(c) })
            break
        case 'Mona':
            if (!direct || c >= 4) add('MonaQ', { c4_magus: c >= 4 && magic && magus })
            if (magic && c >= 2) add('MonaC2')
            if (magic && reaction === 'vaporize') add('MonaMagusGlow', { stack: 3 })
            break
        case 'KamisatoAyato':
            if (kind === 'normal') add('KamisatoAyatoQ')
            break
        case 'Candace':
            if (kind === 'normal' && !physical && !direct && onField) {
                add('CandaceQ')
                if (a4) add('CandaceTalent2', {}, hp)
            }
            break
        case 'Nilou':
            if (a1 && has('Dendro') && count('Dendro', 'Hydro') === elements.length) {
                add('NilouTalent1')
                if (a4 && reaction === 'bloom') add('NilouTalent2', {}, hp)
                if (c >= 2) add('NilouC2', { hydro: hit === 'Hydro', dendro: hit === 'Dendro' })
            }
            break
        case 'Sigewinne':
            if (a1 && !onField && kind === 'skill' && !direct) add('BaseDmg', {}, { value: 'hp' })
            if (c >= 2 && hit === 'Hydro') add('ResMinus', { p: 35 })
            break
        case 'Barbara':
            if (c >= 2 && onField && hit === 'Hydro') add('CustomElementalBonus', { element: 'Hydro', p: 15 })
            break
        case 'Aino':
            if (c >= 1 && onField) add('AinoC1')
            if (c >= 6 && onField && lunar) add('AinoC6', { full_moon: full })
            break
        case 'Columbina': {
            const branches = ['Electro', 'Dendro', 'Geo'].filter(has)
            const type = branches.includes(hit) ? hit : branches[0]
            if (lunar) {
                add('ColumbinaP1', {}, hp)
                add('ColumbinaQ')
                if (c >= 1) add('ColumbinaConstellation')
            }
            if (c >= 2 && onField && full && type) add('ColumbinaC2',
                { type_index: ['Hydro', 'Electro', 'Dendro', 'Geo'].indexOf(type), full_moon: true }, hp)
            if (c >= 6 && type && [type, 'Hydro'].includes(hit)) add('ColumbinaC6', { elements: ['Hydro', type] })
            break
        }
        case 'AetherPyro': case 'LuminePyro':
            if (c >= 1 && onField && !direct) add('CustomBonus', { p: isNightsoul(target.name) ? 15 : 6 })
            break
        case 'Amber': if (c >= 6 && scalesWithAttack) add('AmberC6'); break
        case 'HuTao': if (a1) add('HuTaoTalent1'); break
        case 'Klee':
            if (c >= 2 && !direct) add('KleeC2')
            if (c >= 6 && hit === 'Pyro') add('KleeC6')
            break
        case 'Thoma':
            if (a1 && onField) add('ThomaTalent1', { stack: 5 })
            if (c >= 6 && attack) add('ThomaC6')
            break
        case 'Xinyan':
            if (physical && a4 && onField) add('XinyanTalent2')
            if (physical && c >= 4) add('XinyanC4')
            break
        case 'Yoimiya': if (a4 && scalesWithAttack) add('YoimiyaTalent2', { talent1_stack: 10 }); break
        case 'Chevreuse':
            if (role === 'Electro' || role === 'Pyro') {
                if (has('Electro') && a1 && count('Pyro', 'Electro') === elements.length) add('ChevreuseTalent1')
                if (has('Electro') && a4 && scalesWithAttack) add('ChevreuseTalent2', {}, hp)
                if (c >= 6 && onField) add('ChevreuseC6', { stack: 3 })
            }
            break
        case 'Mavuika':
            if (a4 && onField && !direct) add('MavuikaTalent2', { fighting_spirit: 200 })
            if (c >= 2 && !direct) add('MavuikaC2')
            break
        case 'Durin': {
            const candidates = ['Dendro', 'Electro', 'Anemo', 'Geo', 'Hydro', 'Cryo']
            const other = candidates.includes(hit) ? hit : candidates.find(has)
            const reaction_element = candidates.indexOf(other) + 1
            if (a1 && reaction_element && reaction_element <= 4) add('DurinTalent2', { hexerei_secret_rite: magic, reaction_element })
            if (c >= 1 && onField && !direct) add('DurinC1', {}, atk)
            if (c >= 2 && other && !direct) add('DurinC2', { reaction_element })
            if (c >= 6 && !direct) add('DurinC6')
            break
        }
        case 'Nicole': {
            const ascended = a1 && (onField || magus)
            if (scalesWithAttack) add('NicoleE', { ascended }, { nicole_atk: 'atk' })
            if (c >= 2 && ascended) add('NicoleC2', { elements: [role] })
            if (c >= 4 && ascended && !direct) add('NicoleC4', {}, { nicole_atk: 'atk' })
            if (c >= 6 && ascended && !direct) add('NicoleC6')
            break
        }
        case 'Aloy': if (a1 && scalesWithAttack) add('AloyTalent1'); break
        case 'Chongyun': if (a4 && hit === 'Cryo') add('ChongyunTalent2'); break
        case 'Diona':
            if (c >= 6 && onField && highHp) add('DionaC6G50')
            if (c >= 6 && onField && reaction.startsWith('direct_stellar')) add('DionaC6StellarConduct')
            break
        case 'Eula': if (physical || hit === 'Cryo') add('EulaE'); break
        case 'Ganyu':
            if (hit === 'Cryo' && a4 && onField) add('GanyuTalent2')
            if (hit === 'Cryo' && c >= 1) add('GanyuC1')
            break
        case 'KamisatoAyaka': if (c >= 4 && !direct) add('KamisatoAyakaC4'); break
        case 'Mika':
            if (physical && onField) add('Mika', { stack_talent2: Number(a1 && c >= 2) + Number(a4), rate_c6: Number(c >= 6) })
            break
        case 'Rosaria':
            if (a4) add('RosariaTalent2', {}, { crit: 'critical' })
            if (c >= 6 && physical) add('RosariaC6')
            break
        case 'Citlali':
            if (a1 && (has('Hydro') || has('Pyro')) && (['Hydro', 'Pyro'].includes(hit) || c >= 2)) add('CitlaliTalent1')
            if (c >= 1 && onField && !direct) add('CitlaliC1', {}, em)
            if (c >= 6 && ['Hydro', 'Pyro'].includes(hit)) add('CitlaliC6', { stack: 40 })
            break
        case 'Lohen':
            if (a4 && scalesWithAttack && (reaction === 'melt' || ['Electro', 'Hydro', 'Geo', 'Anemo'].includes(hit))) add('LohenTalent2')
            if (c >= 2) add('LohenC2')
            break
        case 'AetherElectro': case 'LumineElectro':
            if (c >= 2 && hit === 'Electro') add('ResMinus', { p: 15 })
            break
        case 'Beidou':
            if (c >= 6 && hit === 'Electro') add('BeidouC6')
            if (c >= 6 && scene.stellar && (hit === 'Cryo' || onField)) add('BeidouC6StellarConduct', { recipient_on_field: onField })
            break
        case 'Fischl':
            if (magic && onField && (has('Pyro') || has('Hydro'))) add('FischlWitchEve', {
                overload_rate: Number(has('Pyro')), electro_charged_rate: Number(has('Hydro')), coordinated_attack_rate: Number(c >= 6),
            })
            break
        case 'KujouSara': if (frontAttack) add('KujouSaraEOrQ', {}, { base_atk: 'base_atk' }); break
        case 'Lisa': if (a4 && !direct) add('LisaTalent2'); break
        case 'RaidenShogun':
            if (kind === 'burst' && energy[target.name] && !direct) add('RaidenShogunE', { energy: energy[target.name] })
            if (c >= 4 && scalesWithAttack) add('RaidenShogunC4')
            break
        case 'Razor': if (c >= 4 && !direct) add('RazorC4'); break
        case 'YaeMiko': if (c >= 4 && hit === 'Electro') add('YaeMikoC4'); break
        case 'Iansan':
            if (onField && scalesWithAttack) add('IansanTalent2', { nightsoul: 42, skill_level: character.skill3 + 1,
                off_field_buff: c >= 2 && a1 }, atk)
            break
        case 'Ororon':
            if (c >= 6 && a1 && onField && (has('Hydro') || scene.party.some(id => id !== name && isNightsoul(id)))) add('OroronC6', { stack: 3 })
            break
        case 'Alyosha':
            if (onField) add('AlyoshaHunterPrecision', { stacks: c >= 6 ? 2 : 1, stellar_conduct: scene.stellar })
            break
        case 'Ineffa':
            if (a4 && onField) add('IneffaTalent3', {}, atk)
            if (reaction === 'direct_moonelectro') {
                add('IneffaMoonelectroRelay', {}, atk)
                if (c >= 1) add('IneffaC1', {}, atk)
            }
            break
        case 'Flins':
            if (reaction === 'direct_moonelectro') {
                add('FlinsTalent1', {}, atk)
                if (c >= 6 && full) add('FlinsC6', { full_moon: true })
            }
            if (hit === 'Electro' && c >= 2 && full) add('FlinsC2', { full_moon: true })
            break
        case 'Faruzan':
            if (hit === 'Anemo') add('FaruzanQ', { rate_talent2: Number(a4 && !direct) }, a4 && !direct ? { base_atk: 'base_atk' } : {})
            break
        case 'Jean': if (c >= 4 && hit === 'Anemo') add('JeanC4'); break
        case 'ShikanoinHeizou': if (a4) add('ShikanoinHeizouTalent2'); break
        case 'Ifa':
            // Ifa must stay on field for another character's reaction to benefit.
            if (a1 && !onField && (reaction === 'direct_moonelectro' || reaction === 'direct_stellarswirl' ||
                reaction === 'electro_charged' || reaction.startsWith('swirl_'))) {
                add('IfaTalent2', { rescue_essentials: rescueEssentials(character) })
            }
            break
        case 'Venti':
            if (c >= 2 && (hit === 'Anemo' || physical)) add('VentiC2')
            if (c >= 6 && (hit === 'Anemo' || swirlable)) add('VentiC6', { is_convert: swirlable, element: swirlable ? hit : 'Electro' })
            if (magic && onField && role === 'Anemo' && infusion) add('VentiSongOfTime')
            break
        case 'Xianyun':
            if (kind === 'plunging') {
                if (a1) add('XianyunTalent1', { stack: 1 })
                if (a4 && onField) add('XianyunTalent2', {}, atk)
            }
            break
        case 'Jahoda':
            if (a4 && onField && highHp) add('JahodaTalent2')
            if (c >= 6 && full && moonLevelFor(target.name, [])) add('JahodaC6')
            break
        case 'Prune':
            if (magic && magus && role === 'Anemo' && infusion) add('PruneTalent1')
            if (a4 && infusion && !direct) add('PruneTalent2', {}, { prune_atk: 'atk' })
            if (c >= 6 && onField && infusion && scalesWithAttack) add('PruneC6')
            break
        case 'AetherGeo': case 'LumineGeo':
            if (c >= 1 && onField) add('Critical', { p: 10 })
            break
        case 'Albedo':
            if (a4) add('AlbedoTalent2')
            if (c >= 4 && kind === 'plunging') add('AlbedoC4')
            if (c >= 6 && onField && infusion) add('AlbedoC6')
            if (magic && !direct) add('AlbedoWitchEve', { isotoma_team_rate: 1, fumo_team_rate: Number(magus) }, defense)
            break
        case 'AratakiItto': if (c >= 4) add('AratakiIttoC4'); break
        case 'Gorou':
            if (onField) {
                add('GorouE1')
                if (count('Geo') >= 3 && hit === 'Geo') add('GorouE3')
            }
            if (a1) add('GorouTalent1')
            if (c >= 6 && hit === 'Geo') add('GorouC6', { level: Math.min(3, count('Geo')) })
            break
        case 'Ningguang': if (a4 && hit === 'Geo' && onField) add('NingguangTalent2'); break
        case 'Yunjin':
            if (kind === 'normal' && !direct) {
                add('YunjinQ', { talent2: a4, ele_count: new Set(elements).size }, defense)
                if (c >= 2) add('YunjinC2')
            }
            break
        case 'Kachina': if (c >= 4 && onField) add('KachinaC4', { character_count: 1 }); break
        case 'Xilonen': {
            const n = count(...swirlElements)
            const active = el => el === 'Geo' ? c >= 2 || a1 && n === 2 : a1 && n >= 2 && swirlElements.includes(el)
            if (active(hit)) add('XilonenE', { elements: [hit] })
            if (c >= 2 && active(role) && role !== 'Electro') add('XilonenC2', { elements: [role] })
            if (c >= 4 && attack && !direct) add('XilonenC4', {}, defense)
            break
        }
        case 'Zibai':
            if (reaction === 'direct_mooncrystallize') {
                add('ZibaiTalent1', {}, defense)
                if (!onField && c >= 2) add('ZibaiC2')
            }
            break
        case 'Linnea':
            if (reaction === 'direct_mooncrystallize') {
                add('LinneaTalent1', {}, defense)
                if (c >= 1) add('LinneaC1', { c6: c >= 6, hit_mode: 0 }, defense)
                if (c >= 6 && full) add('LinneaC6')
            }
            if (a1 && hit === 'Geo') add('LinneaTalent2', { mode: scene.moon })
            if (a4 && onField && moonLevelFor(target.name, [])) add('LinneaTalent3', {}, defense)
            if (c >= 2 && ['Geo', 'Hydro'].includes(role)) add('LinneaC2')
            if (c >= 4 && onField && has('Hydro')) add('LinneaC4')
            break
        case 'Illuga':
            if (onField && (reaction === 'direct_mooncrystallize' || hit === 'Geo' && !direct)) {
                // The recipient buff takes a tier, unlike the caster's actual party count.
                add('IllugaQ', { team_hydro_geo_count: a4 ? illugaPartyCount(elements) : 0 }, em)
            }
            if (a1 && (hit === 'Geo' || full)) add('IllugaP2', { full_moon: full })
            if (c >= 4 && onField && has('Hydro')) add('IllugaC4')
            break
        case 'AetherDendro': case 'LumineDendro':
            if (a1 && onField) {
                add('ElementalMastery', { value: 60 })
                if (c >= 6 && ['Hydro', 'Electro', 'Dendro'].includes(hit)) add('CustomElementalBonus', { element: hit, p: 12 })
            }
            break
        case 'Baizhu':
            if (a4 && onField && ['aggravate', 'spread', 'direct_moonbloom', 'burning', 'bloom', 'burgeon', 'hyperbloom'].includes(reaction)) {
                add('BaizhuTalent2', {}, hp)
            }
            if (c >= 4) add('BaizhuC4')
            break
        case 'Collei': if (c >= 4) add('ElementalMastery', { value: 60 }); break
        case 'Nahida':
            if (a1 && onField) add('NahidaTalent1', {}, { max_em: 'elemental_mastery' })
            if (c >= 2 && (has('Electro') || reaction === 'direct_moonbloom')) add('NahidaC2', { marked: true,
                def_minus: has('Electro') && !has('Hydro') })
            break
        case 'Tighnari':
            if (c >= 4) add('TighnariC4', { after_reaction: has('Electro') || has('Hydro') || has('Pyro') })
            break
        case 'Yaoyao':
            if (c >= 1 && hit === 'Dendro' && onField) add('CustomElementalBonus', { element: 'Dendro', p: 15 })
            break
        case 'Kirara': if (c >= 6 && !physical && !direct) add('CustomBonus', { p: 12 }); break
        case 'Emilie': if (c >= 2 && hit === 'Dendro') add('EmilieC2'); break
        case 'Kinich': if (c >= 2 && hit === 'Dendro') add('ResMinus', { p: 30 }); break
        case 'Nefer':
            if (reaction === 'direct_moonbloom') add('NeferTalent1', {}, em)
            if (c >= 4 && hit === 'Dendro') add('ResMinus', { p: 20 })
            break
        case 'Lauma':
            if (['Dendro', 'Hydro'].includes(hit)) add('LaumaSkillResMinus')
            if (reaction === 'direct_moonbloom') {
                add('LaumaTalent1', {}, em)
                if (a1 && full) add('LaumaTalent2', { mode: 2 })
                add('LaumaBurst', { full_moon: full, stacks_available: 1 }, em)
                if (c >= 6 && full) add('LaumaC6')
            }
            break
    }
}
