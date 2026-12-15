import data, { analyzeArtifact, createScoreEvaluator, getMarkClass, scoreTemplate, rankingVariants } from './vendor/miao.mjs'

export const STAT_KEYS = {
    lifeStatic: 'hpPlus', lifePercentage: 'hp', attackStatic: 'atkPlus', attackPercentage: 'atk',
    defendStatic: 'defPlus', defendPercentage: 'def', elementalMastery: 'mastery', recharge: 'recharge',
    critical: 'cpct', criticalDamage: 'cdmg', cureEffect: 'heal', physicalBonus: 'phy',
    fireBonus: 'pyro', waterBonus: 'hydro', iceBonus: 'cryo', thunderBonus: 'electro',
    windBonus: 'anemo', rockBonus: 'geo', dendroBonus: 'dendro'
}
export const POSITIONS = ['flower', 'feather', 'sand', 'cup', 'head']
const FLAT = new Set(['lifeStatic', 'attackStatic', 'defendStatic', 'elementalMastery'])
const round = n => Math.round(n * 10) / 10
export { getMarkClass }

export const VESNA_SCORE_TEMPLATES = Object.freeze({
    normal: Object.freeze({ hp: 0, atk: 75, def: 0, cpct: 100, cdmg: 100, mastery: 0, dmg: 100, phy: 0, recharge: 55, heal: 0 }),
    stellar: Object.freeze({ hp: 0, atk: 75, def: 0, cpct: 100, cdmg: 100, mastery: 75, dmg: 0, phy: 0, recharge: 55, heal: 0 })
})
const isVesna = name => name === '薇斯纳'
const supported = name => isVesna(name) || Object.hasOwn(data.usefulAttr, name)
const scoreOptions = context => {
    if (!isVesna(context.name)) return context.options || {}
    const mode = context.options?.scoreMode === 'stellar' ? 'stellar' : 'normal'
    return { ...context.options, elem: 'anemo', fixedWeights: VESNA_SCORE_TEMPLATES[mode],
        fixedTitle: mode === 'stellar' ? '薇斯纳-直接星扩散·固定词条评分' : '薇斯纳-普通风伤·固定词条评分' }
}
const scoreEvaluator = (context, artifacts) => createScoreEvaluator(context.name, artifacts, scoreOptions(context))
export function selectedScoreProfile(context, artifacts) {
    if (!context?.name || !supported(context.name)) return null
    const options = scoreOptions(context)
    const profile = scoreTemplate(context.name, options)
    if (options.fixedWeights) return { title: options.fixedTitle || `${context.name}-固定词条评分`,
        weights: isVesna(context.name) ? profile.weights : null, profile }
    const weapon = options.weapon || {}
    profile.rule = {
        name: context.name, cons: options.cons || 0,
        weapon: options.weaponName || weapon.name || '', refinement: options.weaponAffix ?? weapon.affix ?? 1,
        energy_weapon: weapon.bonusKey === 'recharge', attrs: options.charAttrs || {},
        sets: options.artisSets || [], mains: artifacts.map(a => [a.pos, a.mainKey]),
    }
    return { weights: null, profile }
}
export function characterScoreProfiles(artifact) {
    const groups = rankingVariants().filter(group => !isVesna(group[0].name)).map(group =>
        group.map(({name, elem, label}) => [label, selectedScoreProfile({name, options: {elem}}, [artifact]).profile]))
    for (const name of ['薇斯纳', '薇斯纳·星扩散']) {
        groups.push([[name, selectedScoreProfile(rankingContext(name), [artifact]).profile]])
    }
    return groups
}
const travelerElements = { 风: 'anemo', 岩: 'geo', 雷: 'electro', 草: 'dendro', 水: 'hydro', 火: 'pyro', 冰: 'cryo' }
export const scoreCharacterNames = Object.keys(data.usefulAttr)
    .filter(name => name !== '薇斯纳')
    .flatMap(name => name === '旅行者' ? Object.keys(travelerElements).map(elem => `旅行者（${elem}）`) : [name])
    .concat('薇斯纳', '薇斯纳·星扩散')

export function toScoreArtifact(item) {
    if (!item) return null
    const pos = POSITIONS.indexOf(item.position)
    const convert = tag => {
        if (!STAT_KEYS[tag?.name] || !Number.isFinite(tag.value) || tag.value < 0) throw new Error('圣遗物词条数据无效')
        return [STAT_KEYS[tag.name], tag.value * (FLAT.has(tag.name) ? 1 : 100)]
    }
    if (pos < 0) throw new Error('圣遗物部位无效')
    const [mainKey, mainValue] = convert(item.mainTag)
    return { pos, mainKey, mainValue, subs: Object.fromEntries(item.normalTags.map(convert)), setName: item.setName }
}

export function scoreRanking(item) {
    const a = toScoreArtifact(item)
    if (!a) return { score: 0, characters: [] }
    const ranking = analyzeArtifact({ pos: a.pos, main: a.mainKey, value: a.mainValue, subs: a.subs }, { topN: 1000 })
    ranking.characters = ranking.characters.filter(row => row.name !== '薇斯纳')
    for (const [name, mode] of [['薇斯纳', 'normal'], ['薇斯纳·星扩散', 'stellar']]) {
        const evaluator = scoreEvaluator({ name: '薇斯纳', options: { scoreMode: mode } }, [a])
        ranking.characters.push({ name, score: round(evaluator.score(a)) })
    }
    ranking.characters.sort((x, y) => y.score - x.score)
    const top = ranking.characters.slice(0, Math.ceil(ranking.characters.length / 2))
    ranking.score = round(top.reduce((sum, row) => sum + row.score, 0) / top.length)
    return ranking
}

export function equippedScoreContext({ character, label, element, weaponName, weaponAffix, panel, items, sets, locale }) {
    return { name: /^(Aether|Lumine)/.test(character.name) ? '旅行者' : label, label, options: {
        elem: element.toLowerCase(), cons: character.constellation,
        scoreMode: character.name === 'Vesna' && character.params?.Vesna?.radiance ? 'stellar' : 'normal',
        weaponName, weaponAffix, charAttrs: panelScoreAttributes(panel), artisSets: scoreSetNames(items, sets, locale)
    } }
}

export const incompleteGrade = '未齐装'
export const unsupportedScore = count => ({
    supported: false, title: '暂无该角色的评分规则', artifacts: [], total: null, grade: '待适配', count
})

export function scoreBuild(items, context) {
    const artifacts = items.filter(Boolean).map(toScoreArtifact)
    if (!context?.name || !supported(context.name)) {
        return unsupportedScore(artifacts.length)
    }
    const evaluator = scoreEvaluator(context, artifacts)
    const scores = artifacts.map(a => {
        const raw = evaluator.score(a)
        return { pos: a.pos, score: round(raw), grade: getMarkClass(raw) }
    })
    const total = round(scores.reduce((s, a) => s + a.score, 0))
    const complete = artifacts.length === 5 && new Set(artifacts.map(a => a.pos)).size === 5
    return { supported: true, title: evaluator.title, weights: isVesna(context.name) ? evaluator.weights : null,
        artifacts: scores, total, average: round(total / 5),
        grade: complete ? getMarkClass(total / 5) : incompleteGrade, count: artifacts.length, complete }
}

export function scoreDetails(item, context, equipped = []) {
    const a = toScoreArtifact(item)
    if (!a || !context?.name || !supported(context.name)) return null
    // Candidate replaces the same slot while all other build conditions stay fixed.
    const fullSet = equipped.filter(x => x && x.position !== item.position).map(toScoreArtifact).concat(a)
    const evaluator = scoreEvaluator(context, fullSet)
    const main = evaluator.score({ ...a, subs: {} })
    const raw = evaluator.score(a)
    return { title: evaluator.title, weights: isVesna(context.name) ? evaluator.weights : null,
        score: round(raw), grade: getMarkClass(raw), main: round(main),
        subs: item.normalTags.map(tag => ({ name: tag.name, value: tag.value,
            score: round(evaluator.score({ ...a, subs: { [STAT_KEYS[tag.name]]: a.subs[STAT_KEYS[tag.name]] } }) - main) })) }
}

export function rankingContext(name) {
    if (name === '薇斯纳·星扩散') return { name: '薇斯纳', label: name, options: { elem: 'anemo', scoreMode: 'stellar' } }
    const traveler = name.match(/^旅行者（(.+)）$/)
    return { name: traveler ? '旅行者' : name, label: name,
        options: { elem: traveler ? travelerElements[traveler[1]] : data.charElemMap[name] || '' } }
}

// Preserve percent units expected by miao (31.1, not 0.311).
export function panelScoreAttributes(panel = {}) {
    const sum = key => Object.values(panel[key] || {}).reduce((a, b) => a + Number(b || 0), 0)
    return { hp: sum('hp'), atk: sum('atk'), def: sum('def'), mastery: sum('elemental_mastery'),
        cpct: sum('critical') * 100, cdmg: sum('critical_damage') * 100, recharge: sum('recharge') * 100 }
}

export function scoreSetNames(items, sets, locale) {
    const counts = new Map()
    for (const item of items.filter(Boolean)) {
        if (!counts.has(item.setName)) counts.set(item.setName, new Set())
        counts.get(item.setName).add(item.position)
    }
    const names = []
    for (const [key, positions] of counts) {
        if (positions.size < 4) continue
        const name = locale[sets[key]?.nameLocale] || key
        names.push(name)
        const alias = { '绝缘之旗印': '绝缘', '冰风迷途的勇士': '冰套' }[name]
        if (alias) names.push(alias)
    }
    return names
}
