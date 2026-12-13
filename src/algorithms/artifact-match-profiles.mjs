import { rankingContext, scoreCharacterNames, scoreEvaluator, STAT_KEYS } from './artifact-score/score.mjs'
import { pairSets, setsFor, stylesFor } from './artifact-match-sets.mjs'

const elements = { anemo: '风', pyro: '火', cryo: '冰', hydro: '水', electro: '雷', dendro: '草', geo: '岩' }
const cups = { anemo: 'windBonus', pyro: 'fireBonus', cryo: 'iceBonus', hydro: 'waterBonus',
    electro: 'thunderBonus', dendro: 'dendroBonus', geo: 'rockBonus' }

export function characterRoster(characters, locale) {
    const roles = new Map()
    for (const role of Object.values(characters)) {
        const elem = role.element.toLowerCase()
        const name = /^(Aether|Lumine)/.test(role.name) ? '旅行者（' + elements[elem] + '）' : locale[role.nameLocale]
        if (!roles.has(name)) roles.set(name, { name, elem, ids: [] })
        roles.get(name).ids.push(role.name)
    }
    return [...roles.values()]
}

export const weightKeys = ['atk','hp','def','mastery','recharge','cpct','cdmg','dmg','phy','heal']
export const weightKey = name => STAT_KEYS[name].replace(/Plus$/, '')
export function mainChoices(elem, weights, style) {
    const base = ['attackPercentage', 'lifePercentage', 'defendPercentage', 'elementalMastery']
    const priority = key => weights[key === cups[elem] ? 'dmg' : weightKey(key)] || 0
    function group(keys, slot) {
        const first = [], optional = [], conditional = []
        const best = Math.max(...keys.map(priority))
        for (const key of keys) {
            const w = priority(key)
            if (!w) continue
            if (style === '西风剑辅助' && key === 'critical') conditional.push(key)
            else if (w === best || (slot === 'cup' && key === cups[elem] && w >= 75)) first.push(key)
            else if (w >= 70) optional.push(key)
            else conditional.push(key)
        }
        return { first, optional, conditional }
    }
    return { sand: group([...base, 'recharge'], 'sand'), cup: group([...base, cups[elem], 'physicalBonus'], 'cup'),
        head: group([...base, 'critical', 'criticalDamage', 'cureEffect'], 'head') }
}

// Only used after the user creates a profile. Level 90, ascension 6 from
// beta-data/roster-attributes.mjs (growth curve index 89 + promotion 6).
const manualBase = {
    安娜丝塔夏: { hp: 12735.75, atk: 356.38, def: 778.55 },
    达妮卡: { hp: 13041.90, atk: 337.24, def: 776.24 },
    瓦列里: { hp: 10004.92, atk: 254.88, def: 703.00 },
}

export function profileContext(profile) {
    const context = rankingContext(profile.name)
    const options = { ...context.options, elem: profile.elem, ...profile.options }
    if (profile.custom && manualBase[profile.name]) options.baseAttr = manualBase[profile.name]
    if (profile.fixed) Object.assign(options, { fixedWeights: profile.weights, fixedTitle: profile.style })
    return { ...context, options }
}

function makeProfile(role, spec) {
    const profile = { name: role.name, elem: role.elem, target: 35, off: true, ...spec,
        id: JSON.stringify([role.name, spec.preset || '', spec.style]), fixed: !!spec.fixed }
    const weights = spec.fixed || scoreEvaluator(profileContext(profile), []).weights
    profile.weights = Object.fromEntries(weightKeys.map(key => [key, weights[key] || 0]))
    profile.pairs = pairSets(role.name, role.elem, weights)
    profile.mains = mainChoices(role.elem, weights, spec.style)
    for (const [slot, keys] of Object.entries(spec.filter || {})) {
        if (keys?.length) profile.mains[slot] = { first: keys, optional: [], conditional: [] }
    }
    if (role.name === '柯莱' && !weights.cdmg) {
        if (!spec.filter?.cup?.length) profile.mains.cup = { first: ['dendroBonus'], optional: ['elementalMastery'], conditional: ['attackPercentage'] }
        if (!spec.filter?.head?.length) profile.mains.head = { first: ['critical'], optional: ['elementalMastery'], conditional: ['criticalDamage'] }
    }
    profile.conditions = {}
    if (!spec.fixed) {
        if (['行秋','夜兰'].includes(role.name) && !weights.mastery) profile.conditions.mastery = '蒸发'
        if (['枫原万叶','钟离','云堇','五郎','申鹤','珐露珊','迪奥娜','夏洛蒂','白术','早柚','希诺宁','班尼特'].includes(role.name)
            && !weights.cpct && !profile.options?.weaponName) profile.conditions.cpct = '西风武器'
    }
    return profile
}

export function buildProfiles(roster, presets = [], changes = {}) {
    const result = []
    for (const role of roster) {
        if (!scoreCharacterNames.includes(role.name)) continue
        const styles = stylesFor(role.name)
        for (const preset of presets.filter(p => p.name === role.name)) {
            styles.push({ ...setsFor(role.name), ...preset, style: '预设 · ' + preset.preset })
        }
        for (const spec of styles) {
            const profile = makeProfile(role, spec)
            result.push({ ...profile, ...changes[profile.id] })
        }
    }
    return result.concat(Object.values(changes).filter(p => p.custom))
}

export function coverage(roster, profiles) {
    return roster.flatMap(role => {
        const base = profiles.find(p => p.name === role.name && !p.custom && !p.preset)
        const missing = []
        if (!base) missing.push('喵喵权重')
        if (!setsFor(role.name).best.length && !profiles.some(p => p.name === role.name && !p.custom && p.best.length)) missing.push('推荐四件套')
        for (const slot of ['sand','cup','head']) {
            if (!base?.mains[slot].first.length) missing.push(slot)
        }
        if (!base?.pairs.length) missing.push('2+2')
        return missing.length ? [{ ...role, ...setsFor(role.name), missing }] : []
    })
}
