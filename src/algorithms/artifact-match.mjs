import { enhancementOutcomes } from './artifact-enhancement.mjs'
import { profileContext, weightKey } from './artifact-match-profiles.mjs'
import { STAT_KEYS, scoreEvaluator, toScoreArtifact } from './artifact-score/score.mjs'
import { canonical } from './artifact-score/cache.mjs'

export const setOrder = ['收益较低', '散件', '2+2', '可选四件套', '推荐四件套']
const round = n => Math.round(n * 10) / 10
export const identity = name => name.startsWith('旅行者（') ? '旅行者' : name.startsWith('奇偶·') ? '奇偶' : name
export function affinity(profile, item, setName) {
    const choice = profile.mains[item.position]
    const key = item.mainTag.name
    const main = !choice || choice.first.includes(key) ? '首选' : choice.optional.includes(key) ? '可选'
        : choice.conditional.includes(key) ? '条件适用' : '不适用'
    const rank = profile.best.includes(setName) ? 4 : profile.alternatives.includes(setName) ? 3
        : profile.pairs.length >= 2 && profile.pairs.includes(setName) ? 2 : profile.off ? 1 : 0
    return { main, rank, set: setOrder[rank], eligible: rank > 0 && main !== '不适用' }
}

// Miao uses displayed values. Merge hidden histories here only, after all rolls.
// Each column index refers to the same terminal event for every role.
function preparePiece(item) {
    const plan = enhancementOutcomes(item, { displayedOnly: true })
    const actual = toScoreArtifact(item)
    const full = toScoreArtifact({ ...item, mainTag: plan.mainTag })
    const size = plan.outcomes.length
    const mass = new Float64Array(size)
    const columns = Object.create(null)
    for (let i = 0; i < size; i++) {
        const row = plan.outcomes[i]
        mass[i] = row.probability
        if (!plan.remaining) continue
        for (let j = 0; j < row.lines.length; j++) {
            const line = row.lines[j], key = STAT_KEYS[line.name]
            columns[key] ??= new Float64Array(size)
            columns[key][i] = row.displayed[j] * (line.scale === 100 ? 1 : 100)
        }
    }
    const totals = new Float64Array(size)
    return { item, actual, full, mass, columns, totals, initial:plan.initial, next: plan.next.map(({ conditional, ...step }) => step),
        fourth: plan.fourth, remaining: plan.remaining, rollCounts: plan.rollCounts, ambiguous: plan.ambiguous }
}

function describe(piece, profile, evaluator) {
    const { actual, item, rollCounts, next, remaining, fourth } = piece
    const weights = evaluator.weights
    const effective = name => weights[weightKey(name)] > 0
    const slot = evaluator.prepare(actual)
    const tags = item.normalTags.map(({ name, value }, index) => {
        const key = STAT_KEYS[name], attr = weightKey(name)
        const weight = weights[attr] || 0
        const condition = profile.conditions[attr]
        const kind = weight ? (weight >= 75 && !key.endsWith('Plus') ? '核心' : '次要') : condition ? '条件有效' : '无效'
        const score = slot.finish(slot.main + slot.coefficient(key) * actual.subs[key]) - slot.finish(slot.main)
        return { name, value, weight, condition, kind, score: round(score), ...rollCounts[index] }
    })
    const valid = tags.filter(t => effective(t.name))
    const upgrades = valid.reduce((sum, tag) => sum + tag.min, 0)
    const maxUpgrades = valid.reduce((sum, tag) => sum + tag.max, 0)
    const effectiveChance = next.reduce((sum, step) => sum + (effective(step.name) ? step.probability : 0), 0)
    const expectedHits = fourth.length ? effectiveChance + (remaining - 1) * (valid.length + effectiveChance) / 4
        : remaining * valid.length / 4
    return { current: round(evaluator.score(actual)), mainScore: round(slot.finish(slot.main)), title: evaluator.title,
        tags, effective: valid.length, upgrades, maxUpgrades, effectiveChance, expectedHits,
        fourth: fourth.map(step => ({ ...step, effective: effective(step.name) })) }
}

// Each tied maximum is a possible best roll. Keep per-attribute maxima
// over those events, using exactly the same displayed units as the scorer.
const columnNames = Object.fromEntries(Object.entries(STAT_KEYS).map(([name,key]) => [key,name]))
function upperBounds(piece, include) {
    const values = Object.fromEntries(piece.item.normalTags.map(t => [t.name,t.value]))
    for (const [key, amounts] of Object.entries(piece.columns)) {
        let max = 0
        for (let i = 0; i < amounts.length; i++) if (!include || include(i)) max = Math.max(max,amounts[i])
        const percent = !key.endsWith('Plus') && key !== 'mastery'
        values[columnNames[key]] = Number((max / (percent ? 100 : 1)).toFixed(8))
    }
    return values
}

function evaluate(piece, profile, hits, detail, competition, best) {
    const evaluator = scoreEvaluator(profileContext(profile), [piece.actual])
    const row = describe(piece, profile, evaluator)
    if (competition) row.weights = evaluator.weights
    const slot = evaluator.prepare(piece.full)
    const totals = piece.totals.fill(slot.main)
    for (const [key, amounts] of Object.entries(piece.columns)) {
        const coefficient = slot.coefficient(key)
        if (coefficient) for (let i = 0; i < totals.length; i++) totals[i] += coefficient * amounts[i]
    }
    let min = Infinity, max = -Infinity, expected = 0, chance = 0
    const bins = new Map()
    for (let i = 0; i < totals.length; i++) {
        const score = piece.remaining ? round(slot.finish(totals[i])) : row.current
        if (best) totals[i] = score
        const p = piece.mass[i]
        if (score >= profile.target) {
            chance += p
            if (hits) hits[i] = 1
        }
        min = Math.min(min, score)
        max = Math.max(max, score)
        expected += score * p
        if (detail) bins.set(score, (bins.get(score) || 0) + p)
    }
    if (best) row.bestStats = upperBounds(piece,i => totals[i] === max)
    const distribution = Array.from(bins, ([score, probability]) => ({ score, probability })).sort((a,b) => a.score - b.score)
    return { ...row, min, max, expected: min === max ? min : expected, chance: min >= profile.target ? 1 : chance, distribution }
}

function summarize(rows) {
    const usable = new Set(), possible = new Set(), sets = new Set(), off = new Set()
    for (const row of rows) {
        if (!row.eligible || !(row.chance || row.current >= row.target)) continue
        const id = identity(row.name)
        if (row.current >= row.target) usable.add(id)
        else possible.add(id)
        if (row.rank >= 2) sets.add(id)
        else off.add(id)
    }
    for (const id of usable) possible.delete(id)
    for (const id of sets) off.delete(id)
    return { current: usable.size, potential: possible.size, count: usable.size + possible.size,
        setCount: sets.size, offCount: off.size }
}

export function selectProfiles(profiles, scope, names) {
    return profiles.filter(p => scope === 'all' || (scope === 'preset' ? p.preset : names.includes(p.name)))
}

export function matchesFilter(result, filter) {
    if (filter.none) return result.count === 0 && !result.incomplete
    if (result.count < filter.count) return false
    return result.rows.some(r => r.eligible && (r.chance || r.current >= r.target)
        && (!filter.name || r.name === filter.name) && (!filter.style || r.id === filter.style)
        && (filter.set !== 'set' || r.rank >= 2) && (filter.set !== 'off' || r.rank === 1)
        && r.effective >= (filter.effective || 0) && r.upgrades >= (filter.upgrades || 0)
        && r.expected + 1e-9 >= (filter.expected || 0) && r.max >= (filter.max || 0)
        && r.chance * 100 + 1e-9 >= (filter.chance || 0))
}

export function createMatcher() {
    let previous, piece
    function match(item, setName, profiles, { detail = true, progress, competition = false, bestProfile } = {}) {
        const key = canonical([item.position, item.level, item.star, item.mainTag, item.normalTags, item.unactivatedTags])
        if (previous !== key) {
            piece = preparePiece(item)
            previous = key
        }
        const hits = new Uint8Array(piece.mass.length)
        const rows = []
        for (const [index, profile] of profiles.entries()) {
            const fit = affinity(profile, item, setName)
            if (fit.eligible || detail) {
                const scores = evaluate(piece, profile, fit.eligible ? hits : null, detail, competition, competition && profile.id === bestProfile)
                const record = { id: profile.id, name: profile.name, style: profile.style, target: profile.target, ...fit, ...scores }
                if (!detail) {
                    delete record.tags
                    delete record.distribution
                    delete record.fourth
                }
                rows.push(record)
            }
            if (progress && (index % 8 === 7 || index === profiles.length - 1)) progress(index + 1, profiles.length)
        }
        const probability = piece.mass.reduce((n, p, i) => n + hits[i] * p, 0)
        const extras = {}
        if (competition) {
            piece.ceiling ??= upperBounds(piece)
            extras.ceiling = piece.ceiling
            extras.remaining = piece.remaining
            if (rows.length === 1) {
                const useful = rows[0].effective
                extras.initialEffective = [Math.max(0, useful - item.normalTags.length + piece.initial[0]),
                    Math.min(useful, piece.initial[1])]
            }
        }
        return { ...extras, ...summarize(rows), rows, probability: hits.every(Boolean) ? 1 : probability, ambiguous: piece.ambiguous }
    }
    return match
}
export const matchArtifact = createMatcher()

// Compact per-profile summaries are retained in the inventory worker. A change
// to one preset invalidates that profile only, including across filter changes.
export function createInventoryMatcher() {
    const match = createMatcher()
    const cache = new Map(), versions = new Map()
    return ({ items, sets, profiles, filter }, progress) => {
        const ids = []
        let invalid = 0, reused = 0
        // Character-only filters do not need to evaluate unrelated profiles.
        if (filter.name && !filter.none && !filter.count) {
            profiles = profiles.filter(p => p.name === filter.name && (!filter.style || filter.style === p.id))
        }
        const keys = profiles.map(p => {
            const next = canonical(p)
            if (versions.get(p.id) !== next) {
                for (const rows of cache.values()) rows.delete(p.id)
                versions.set(p.id, next)
            }
            return p.id
        })
        let lastUpdate = 0
        for (const [index, item] of items.entries()) {
            const set = sets[item.setName]
            const key = canonical([set,item.position,item.star,item.level,item.mainTag,item.normalTags,item.unactivatedTags])
            const stored = cache.get(key) || new Map()
            const needed = profiles.filter(p => !stored.has(p.id))
            try {
                if (needed.length) {
                    const result = match(item, set, needed, { detail: false })
                    for (const p of needed) stored.set(p.id, null)
                    for (const r of result.rows) stored.set(r.id, { id: r.id, name: r.name, eligible: r.eligible, rank: r.rank,
                        current: r.current, chance: r.chance, target: r.target, effective: r.effective, upgrades: r.upgrades,
                        expected: r.expected, max: r.max })
                    cache.set(key, stored)
                    if (cache.size > 2000) cache.delete(cache.keys().next().value)
                } else reused++
                const rows = keys.map(id => stored.get(id)).filter(Boolean)
                if (matchesFilter({ rows, ...summarize(rows) }, filter)) ids.push(item.id)
            } catch (error) {
                if (error.message !== '词条与强化等级不符，无法分析') throw error
                invalid++
            }
            if (progress && (Date.now() - lastUpdate > 80 || index + 1 === items.length)) {
                progress(index + 1, items.length)
                lastUpdate = Date.now()
            }
        }
        return { ids, invalid, reused }
    }
}
