import { generateDsl, skillRows } from './dsl-generator.mjs'
import { bindBuffConfig } from './buff-groups/index.mjs'
import { hitReaction, partyFacts, swirlElements, wearerFacts } from './simple-party.mjs'
import { teammateSetEffects } from './simple-artifact-effects.mjs'
import { teammateWeaponEffects, weaponOutcomes } from './simple-weapon-effects.mjs'
import { representativeHits, hitKind, selectHit, unlockedAt } from './simple-hits.mjs'
import { isMagus } from './single-artifact-effects.mjs'
import { supportEffects, witchEffects } from './simple-supports.mjs'
import { stellarEffects } from './simple-stellar-supports.mjs'
import { characterForScene } from './simple-character-state.mjs'

export { representativeHits }
export const simpleMinArtifactLevel = 16
export const companions = Object.keys(representativeHits)
export const panelLabels = { hp: '生命值上限', atk: '总攻击力', def: '防御力', base_atk: '基础攻击力', elemental_mastery: '元素精通', critical: '暴击率 (%)' }
export const unsupported = '该组合暂未适配简化模式'

export function fourPiece(gear) {
    const counts = new Map()
    for (const piece of gear) {
        const count = (counts.get(piece.set_name) || 0) + 1
        if (count === 4) return piece.set_name
        counts.set(piece.set_name, count)
    }
    return null
}

export function simulatedGear(gear, set) {
    // Only set membership changes. Five matching pieces still trigger the same 2/4-piece tiers.
    return set ? gear.map(piece => ({ ...piece, set_name: set })) : gear
}

const yelanMark = { count: 1 }

export function simpleScene(target, team, characters, names, defaults) {
    const { name } = target
    const elements = [characters[name].element, ...team.map(member => characters[member.name].element)]
    const types = new Set(elements)
    const party = partyFacts([name, ...team.map(member => member.name)], elements)
    const hit = selectHit(target, party, elements)
    const { element, onField, snapshotAttack } = hit
    const row = skillRows(characters[name], names[name]).find(r => r.index === hit.index)
    const kind = hitKind(name, row)
    const reaction = hit.direct ?? hitReaction(element, types)
    const aura = reaction === 'vaporize' ? [element === 'Pyro' ? 'Hydro' : 'Pyro']
        : reaction === 'melt' ? [element === 'Pyro' ? 'Cryo' : 'Pyro'] : [...types]
    const params = defaults.config === 'NoConfig' ? {} : { ...defaults.config[name] }
    const character = characterForScene(target, { ...party, elements, aura }, params)
    const selfBuffs = []
    const self = (id, config) => selfBuffs.push({ name: id, source_character: name, config: config ? { [id]: config } : 'NoConfig' })
    const yelan = name === 'Yelan' ? target : team.find(member => member.name === 'Yelan')?.character
    const hpBuffs = yelan?.constellation >= 4
        ? [{ name: 'YelanC4', source_character: 'Yelan', config: { YelanC4: { ...yelanMark } } }] : []
    if (element === 'Physical' && !party.stellar && types.has('Cryo') && types.has('Electro')) {
        selfBuffs.push({ name: 'ResMinus', config: { ResMinus: { p: 40 } } })
    }
    if (name === 'KamisatoAyaka' && target.constellation >= 4) self('KamisatoAyakaC4')
    if (name === 'Lisa' && unlockedAt(target, 60)) self('LisaTalent2')
    const c = target.constellation
    switch (name) {
        case 'Anastasya':
            // The native Crown hit already applies her own Swirl coefficient.
            if (reaction === 'direct_stellarconduct' && unlockedAt(target, 60)) self('AnastasyaA4')
            break
        case 'KaedeharaKazuha':
            if (c >= 2) self('KaedeharaKazuhaC2')
            break
        case 'Mona':
            self('MonaQ', { skill3: target.skill3 + 1, c4: c >= 4, c4_magus: c >= 4 && party.magic })
            break
        case 'Nahida':
            if (c >= 2 && types.has('Electro') && !types.has('Hydro')) self('NahidaC2', { marked: true, def_minus: true })
            break
        case 'Klee':
            if (c >= 1 && party.magic) self('KleeC1', { effect_active: true, hexerei_secret_rite: true })
            if (c >= 2) self('KleeC2')
            if (c >= 6) self('KleeC6', { is_self: party.magic })
            break
        case 'Eula': self('EulaE', { skill2: target.skill2 + 1 }); break
        case 'Xinyan':
            if (unlockedAt(character, 60)) self('XinyanTalent2')
            if (c >= 4) self('XinyanC4')
            break
        case 'YaeMiko':
            if (c >= 4) self('YaeMikoC4')
            break
        case 'HuTao':
            character.params.HuTao.le_50 = true
            params.after_e = true
            break
        case 'Yelan':
            character.params.Yelan.team_element_count = types.size
            selfBuffs.push(...hpBuffs)
            break
        case 'Xingqiu':
            if (target.constellation >= 2) self('XingqiuC2')
            break
        case 'Xiangling':
            if (unlockedAt(target, 60)) self('XianglingTalent2')
            if (target.constellation >= 1) self('XianglingC1')
            break
        case 'Neuvillette':
            character.params.Neuvillette.current_hp = 100
            params.talent1_stack = unlockedAt(target, 20)
                ? Math.min(3, Number(target.constellation >= 1) + types.size - 1) : 0
            break
        case 'RaidenShogun':
            params.under_e = true
            params.resolve_stack = 60
            break
        case 'Mavuika':
            character.params.Mavuika.fighting_spirit = 200
            params.after_q = true
            break
        case 'Keqing':
        case 'KamisatoAyaka':
            character.params[name].talent2_rate = Number(unlockedAt(target, 60))
            break
        case 'Ganyu':
            params.talent1_rate = Number(unlockedAt(target, 20))
            if (target.constellation >= 1) self('GanyuC1')
            break
        case 'Zhongli':
            self('ZhongliShield')
            break
    }
    const entry = { index: row.index, text: row.text, token: row.token,
        reaction, value: 'e', infusion: 'None', count: 1, weight: 1, params }
    witchEffects(character, { ...party, character, element, elements, onField, entry }, self)
    const generator = { character: name, entries: [entry] }
    const goal = { name: 'MaxATK', params: 'NoConfig', use_dsl: true, dsl_source: generateDsl(generator) }
    const skill = { index: row.index, config: defaults.config === 'NoConfig' ? 'NoConfig' : { [name]: params } }
    const resonance = []
    for (const type of ['Pyro', 'Hydro', 'Cryo']) {
        if (elements.length === 4 && elements.filter(e => e === type).length >= 2) {
            if (type !== 'Cryo' || aura.includes('Cryo') && (reaction === 'melt' || element === 'Cryo' || types.has('Hydro') && !types.has('Pyro'))) {
                resonance.push({ name: 'Resonance' + type + '2', config: type === 'Cryo'
                    ? { ResonanceCryo2: { rate: 1 } } : 'NoConfig' })
            }
        }
    }
    if (elements.length === 4 && elements.filter(e => e === 'Geo').length >= 2) {
        const rate = Number(party.shield)
        resonance.push({ name: 'ResonanceGeo2', config: { ResonanceGeo2: { rate1: rate, rate2: rate } } })
    }
    if (elements.length === 4 && elements.filter(e => e === 'Dendro').length >= 2) {
        resonance.push({ name: 'ResonanceDendro2', config: { ResonanceDendro2: {
            rate1: Number(types.has('Electro') || types.has('Pyro') || types.has('Hydro')),
            rate2: Number(types.has('Electro') || types.has('Hydro') && types.has('Pyro')),
        } } })
    }
    if (party.stellar) resonance.push({ name: 'ResonancePolestarField', config: { ResonancePolestarField: { stacks: 6 } } })
    const nahida = team.find(member => member.name === 'Nahida')
    const shareMastery = Boolean(onField && nahida && unlockedAt(nahida.character, 20))
    return { ...party, sources: team, shareMastery, character, element, elements, aura, kind, scalesWithAttack: hit.scalesWithAttack, generator, entry: { ...row, ...entry }, goal, skill, resonance,
        selfBuffs, hpBuffs, onField, snapshotAttack }
}

// Collect the actual dependencies before asking for values. Binding talent levels,
// constellation and effects stays in the existing buff adapters and native kernel.
export function companionEffects({ name, character, set, weapon }, scene) {
    const { element, entry, onField, snapshotAttack } = scene
    const canSwirl = swirlElements.includes(element)
    const target = scene.character.name
    const scalesWithAttack = scene.scalesWithAttack
    const effects = []
    const add = (id, config = {}, fields = {}) => effects.push({ id, config, fields })
    const advanced = character && unlockedAt(character, 60)
    const unlocked = character && unlockedAt(character, 20)
    const c = character?.constellation
    const wearer = wearerFacts(name, scene)
    teammateSetEffects(set, wearer, scene, add)
    teammateWeaponEffects(name, weapon, wearer, scene, add)
    switch (name) {
        case 'Zhongli': add('ZhongliShield'); break
        case 'Bennett':
            if (scalesWithAttack && (onField || snapshotAttack) && (target !== 'HuTao' || c >= 1)) {
                add('BennettQ', {}, { base_atk: 'base_atk' })
            }
            if (c >= 6 && element === 'Pyro' && (onField || snapshotAttack)) add('BennettC6')
            break
        case 'KaedeharaKazuha':
            if (advanced && canSwirl && !entry.reaction.startsWith('direct_')) add('KaedeharaKazuhaTalent2', { element }, { em: 'elemental_mastery' })
            if (c >= 2 && onField) add('KaedeharaKazuhaC2')
            break
        case 'Sucrose':
            if (unlocked && canSwirl) add('SucroseTalent1')
            if (advanced) add('SucroseTalent2', {}, { em: 'elemental_mastery' })
            if (scene.magic) {
                add('SucroseTalentMagusE')
                if (isMagus(target)) add('SucroseTalentMagusQ')
            }
            if (c >= 6 && canSwirl) add('SucroseC6', { element, magus: scene.magic })
            break
        case 'Xingqiu':
            if (c >= 2 && element === 'Hydro') add('XingqiuC2')
            break
        case 'Xiangling':
            if (advanced && scalesWithAttack && (onField || snapshotAttack)) add('XianglingTalent2')
            if (c >= 1 && element === 'Pyro') add('XianglingC1')
            if (c >= 6 && element === 'Pyro') add('XianglingC6')
            break
        case 'Yelan':
            if (advanced && onField && !entry.reaction.startsWith('direct_')) add('YelanTalent2', { secs: 8 })
            if (c >= 4) add('YelanC4', yelanMark)
            break
        case 'Shenhe':
            if (element === 'Physical') add('ShenheQ')
            if (element === 'Cryo') {
                if (!entry.reaction.startsWith('direct_')) add('ShenheE', {}, { atk: 'atk' })
                add('ShenheQ')
                if (unlocked && onField) add('ShenheTalent1')
            }
            if (advanced) add('ShenheTalent2', { t: Number(['charged', 'normal', 'plunging'].includes(scene.kind)) })
            break
        case 'Escoffier': {
            const count = scene.elements.filter(type => type === 'Hydro' || type === 'Cryo').length
            if (advanced && (element === 'Hydro' || element === 'Cryo')) {
                add('EscoffierTalent3', { hydro_cryo_count: count - 1 })
            }
            if (element === 'Cryo') {
                if (c >= 1 && count === 4) add('EscoffierC1')
                if (c >= 2 && onField && !entry.reaction.startsWith('direct_')) add('EscoffierC2', { rate: 1 }, { atk: 'atk' })
            }
            break
        }
        case 'Layla':
            if (c >= 4 && !entry.reaction.startsWith('direct_') && ['normal', 'charged'].includes(scene.kind)) add('LaylaC4', { rate: 1 }, { hp: 'hp' })
            break
        case 'Vodyanitsa': {
            const star = entry.reaction === 'direct_stellarswirl'
            if (scene.stellarSwirl && unlocked && element === 'Anemo') add('VodyanitsaA1')
            if (element === 'Hydro' || element === 'Cryo') add('VodyanitsaE')
            if (star || (element === 'Hydro' || element === 'Cryo') && !entry.reaction.startsWith('direct_')) {
                // In the ordinary A4 adapter on_field enables the flat addition.
                // This hit can receive it off field. Only C2 checks actual field status.
                if (advanced) add('VodyanitsaA4', { on_field: true, ordinary_mode: !star }, { hp: 'hp' })
                if (c >= 2 && (onField || c >= 6)) add('VodyanitsaC2', { on_field: onField, ordinary_mode: !star })
                if (c >= 6) add('VodyanitsaC6')
            }
            if (c >= 1 && scalesWithAttack) add('VodyanitsaC1', {}, { hp: 'hp' })
            break
        }
        default:
            supportEffects({ name, character }, scene, add)
            stellarEffects({ name, character }, scene, add)
    }
    const fields = new Set(effects.flatMap(effect => Object.values(effect.fields)))
    if (scene.shareMastery) fields.add('elemental_mastery')
    return { effects, fields: [...fields] }
}

// Saturation points of the individual grants. Keep the full panel for any
// other grant from this source (e.g. Columbina C2 and Lauma's burst).
const saturatedInputs = {
    BaizhuTalent2: ['hp', 50000],
    ChevreuseTalent2: ['hp', 40000], ColumbinaP1: ['hp', 35000], IansanTalent2: ['atk', 5000],
    IneffaMoonelectroRelay: ['atk', 2000], FlinsTalent1: ['atk', 2000], SandroneTalent1: ['atk', 2000],
    OdetteTalent1: ['atk', 2000], LaumaTalent1: ['em', 800], NeferTalent1: ['em', 800],
    ZibaiTalent1: ['def', 2000], LinneaTalent1: ['def', 2000], NicoleE: ['nicole_atk', 4000],
    PruneTalent2: ['prune_atk', 4000], AngelosHeptades: ['atk', 2700],
}

export function bindCompanion({ character, effects, values, name }, metadata, sharedMastery) {
    const profile = { constellation: character.constellation, skill1: character.skill1 + 1,
        skill2: character.skill2 + 1, skill3: character.skill3 + 1 }
    return effects.map(({ id, config, fields }) => {
        const manual = { ...config }
        for (const [field, key] of Object.entries(fields)) manual[field] = values[key]
        if (name === 'Sigewinne' && id === 'BaseDmg') {
            manual.value = Math.min(35000, Math.max(0, manual.value - 30000)) * (character.constellation >= 1 ? 0.1 : 0.08)
        }
        if (saturatedInputs[id]) {
            const [key, limit] = saturatedInputs[id]
            manual[key] = Math.min(limit, manual[key])
        }
        const bound = bindBuffConfig(metadata[id], profile, { [id]: manual })
        if (id === 'NahidaTalent1') {
            bound[id].max_em = Math.min(1000, sharedMastery ?? manual.max_em)
            bound[id].include_recipient_em = true
        }
        if (id === 'BeidouC6StellarConduct') return { name: id, source_character: name, config: { [id]: manual } }
        return { name: id, source_character: name, config: bound }
    })
}

// A named DSL state replaces the entire buff list. Assemble it after the
// questions so every roll retains the party, set effects and manual answers.
export function simpleObjective(scene, weapon, team, metadata) {
    const fixed = [...scene.resonance, ...scene.selfBuffs]
    function bindParty(members) {
        const highest = scene.shareMastery ? Math.max(...members.map(m => m.values.elemental_mastery)) : undefined
        return [...fixed, ...members.flatMap(m => bindCompanion(m, metadata, highest))]
    }
    const buffs = bindParty(team)
    let variants = [[]]
    for (const member of team) {
        const automatic = member.fields.filter(key => member.values[key] === member.initial[key])
        const outcomes = member.rollValues.map(roll => ({ ...member, values: { ...member.values,
            ...Object.fromEntries(automatic.map(key => [key, roll[key]])) } }))
        const changes = outcomes.some(m => automatic.some(key => m.values[key] !== member.values[key]))
        variants = variants.flatMap(prior => (changes ? outcomes : [member]).map(m => [...prior, m]))
    }
    const rolls = weaponOutcomes(weapon)
    if (!rolls.length && variants.length === 1) return { buffs, target_function: scene.goal }
    const states = []
    for (const members of variants) {
        const grants = bindParty(members)
        for (const params of rolls.length ? rolls : [{}]) {
            states.push({ name: 'roll' + (states.length + 1), weapon: params,
                buffs: grants.map(({ name, config }) => ({ name, config })) })
        }
    }
    const simpleGenerator = {
        character: scene.character.name, states, simpleAverage: true,
        entries: states.map(({ name }) => ({ ...scene.generator.entries[0], state: name, weight: 1 / states.length })),
    }
    return { buffs, simpleGenerator, target_function: { ...scene.goal, dsl_source: generateDsl(simpleGenerator) } }
}

export function improvement(before, after) {
    const delta = after - before
    return { delta, percent: before > 0 ? delta / before * 100 : null }
}
