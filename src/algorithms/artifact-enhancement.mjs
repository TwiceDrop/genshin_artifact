import { analyzeArtifactSubstats } from './artifact-substat-rolls.mjs'
import { MAIN, MAINS, ROLLS, isFlat, displayValue } from './artifact-score/rules.mjs'

// Same relative weights as Artifact::get_next_stat_name_dist in mona_core.
// Keep tier sums in hundredths of a flat point or basis points of a ratio.
const definitions = {
    lifeStatic: ['HPFixed', 150], attackStatic: ['ATKFixed', 150], defendStatic: ['DEFFixed', 150],
    lifePercentage: ['HPPercentage', 100], attackPercentage: ['ATKPercentage', 100],
    defendPercentage: ['DEFPercentage', 100], elementalMastery: ['ElementalMastery', 100],
    recharge: ['Recharge', 100], critical: ['CriticalRate', 75], criticalDamage: ['CriticalDamage', 75],
}
const stats = Object.fromEntries(Object.entries(definitions).map(([name, [key, weight]]) => {
    const scale = isFlat(key) ? 100 : 10000
    return [name, { name, key, weight, scale, tiers: ROLLS[key].map(n => Math.round(n * scale)) }]
}))
const slots = { flower: 'Flower', feather: 'Feather', sand: 'Sand', cup: 'Goblet', head: 'Head' }
export const maxRoll = Object.fromEntries(Object.values(stats).map(s => [s.name, ROLLS[s.key][3]]))
const mainOnly = {
    cureEffect: 'HealingBonus', physicalBonus: 'PhysicalBonus', fireBonus: 'PyroBonus', waterBonus: 'HydroBonus',
    iceBonus: 'CryoBonus', thunderBonus: 'ElectroBonus', windBonus: 'AnemoBonus', rockBonus: 'GeoBonus', dendroBonus: 'DendroBonus',
}

function fourthOptions(main, tags, pending) {
    if (tags.length === 4) return []
    if (pending) return [{ name: pending.name, probability: 1 }]
    const pool = Object.values(stats).filter(s => s.name !== main && !tags.some(t => t.name === s.name))
    const total = pool.reduce((sum, s) => sum + s.weight, 0)
    return pool.map(s => ({ name: s.name, probability: s.weight / total }))
}

// Suffixes depend only on the four stat types and number of hits. Identical
// sums share one integer path count, regardless of the order of hits.
const suffixes = new Map()
function suffixRolls(lines, hits) {
    const key = hits + ':' + lines.map(s => s.name).join('/')
    if (suffixes.has(key)) return suffixes.get(key)
    let states = [{ sums: [0, 0, 0, 0], count: 1 }]
    for (let n = 0; n < hits; n++) {
        const layer = new Map()
        for (const { sums, count } of states) {
            for (const [i, stat] of lines.entries()) {
                for (const roll of stat.tiers) {
                    const next = sums.slice()
                    next[i] += roll
                    const id = next.join(',')
                    const seen = layer.get(id)
                    if (seen) seen.count += count
                    else layer.set(id, { sums: next, count })
                }
            }
        }
        states = [...layer.values()]
    }
    if (suffixes.size >= 12) suffixes.delete(suffixes.keys().next().value)
    suffixes.set(key, states)
    return states
}

const factorial = [1, 1, 2, 6, 24, 120, 720]
function histories(rows, analysis) {
    const starts = new Map()
    function add(index, sums, count, ways) {
        if (index === rows.length) {
            if (!analysis.budgets.includes(count)) return
            const id = sums.join(',')
            // Count interleavings of the hits after each line's initial roll.
            const paths = Math.round(ways * factorial[count - rows.length])
            const entry = starts.get(id)
            if (entry) entry.paths += paths
            else starts.set(id, { sums, paths })
            return
        }
        const stat = stats[rows[index].name]
        for (const tiers of analysis.candidates[index]) {
            const repeats = [0, 0, 0, 0]
            let sum = 0, permutations = factorial[tiers.length]
            for (const tier of tiers) {
                sum += stat.tiers[tier]
                permutations /= ++repeats[tier]
            }
            add(index + 1, [...sums, sum], count + tiers.length, ways * permutations / factorial[tiers.length - 1])
        }
    }
    add(0, [], 0, 1)
    const total = [...starts.values()].reduce((n, row) => n + row.paths, 0)
    return [...starts.values()].map(row => ({ sums: row.sums, probability: row.paths / total }))
}

export function inspectEnhancement(item) {
    const { level, mainTag, normalTags: tags } = item
    const pending = item.unactivatedTags?.[0]
    const mainKey = stats[mainTag.name]?.key ?? mainOnly[mainTag.name]
    const invalid = () => { throw new Error('词条与强化等级不符，无法分析') }
    const observed = pending ? [...tags, pending] : tags
    if (item.star !== 5 || !Number.isInteger(level) || level < 0 || level > 20 ||
        !MAINS[slots[item.position]]?.includes(mainKey) || observed.some(t => !stats[t.name] || !(t.value > 0)) ||
        (pending && (tags.length !== 3 || level >= 4 || item.unactivatedTags.length !== 1))) invalid()
    const rows = observed.map(t => ({ key: stats[t.name].key, value: t.value }))
    const analysis = analyzeArtifactSubstats(5, level, mainKey, rows)
    if (!analysis.valid) invalid()
    return { analysis, mainKey, pending }
}

// The shared outcome array is scored once. Each next-step branch only needs
// references to its terminal outcomes and their conditional probabilities.
export function enhancementOutcomes(item, { displayedOnly = false } = {}) {
    const { level, mainTag, normalTags: tags } = item
    const remaining = 5 - Math.floor(level / 4)
    const { analysis, mainKey, pending } = inspectEnhancement(item)
    const starts = histories(tags, analysis)
    const fourth = fourthOptions(mainTag.name, tags, pending)
    const original = tags.map(t => stats[t.name])
    const current = starts.map(({ sums, probability }) => ({
        rawValues: sums.map((n, i) => n / original[i].scale), probability,
    }))
    const rollCounts = tags.map((_, index) => {
        const counts = analysis.candidates[index].map(tiers => tiers.length - 1)
        return { min: Math.min(...counts), max: Math.max(...counts) }
    })
    const initial = analysis.totalRange.map(n => n - Math.floor(level / 4) - Number(!!pending))
    const result = { initial, current, rollCounts, remaining, fourth, next: [], nextLevel: remaining ? 24 - remaining * 4 : null,
        ambiguous: starts.length > 1, mainTag: { name: mainTag.name, value: MAIN[mainKey] }, outcomes: [] }
    if (!remaining) {
        result.mainTag = { ...mainTag }
        result.outcomes.push({ normalTags: tags.map(t => ({ ...t })), probability: 1 })
        return result
    }

    const branches = fourth.length ? fourth : original.map(s => ({ name: s.name, probability: 1/4 }))
    const outcomes = new Map()
    const suffixDenominator = 16 ** (remaining - 1)
    for (const branch of branches) {
        const stat = stats[branch.name]
        const lines = fourth.length ? [...original, stat] : original
        const index = lines.indexOf(stat)
        const suffix = suffixRolls(lines, remaining - 1)
        const tiers = pending ? stat.tiers.filter(v => displayValue(stat.key, v / stat.scale) === displayValue(stat.key, pending.value)) : stat.tiers
        for (const tier of tiers) {
            const probability = branch.probability / tiers.length
            const conditional = new Map()
            for (const start of starts) {
                const base = fourth.length ? [...start.sums, tier] : start.sums.slice()
                if (!fourth.length) base[index] += tier
                for (const { sums, count } of suffix) {
                    // Preserve hidden precision for per-roll scores. Miao uses displayed totals.
                    const totals = sums.map((n, i) => base[i] + n)
                    const displayed = displayedOnly && totals.map((n, i) => displayValue(lines[i].key, n / lines[i].scale))
                    const id = lines[3].name + ':' + (displayed || totals).join(',')
                    let row = outcomes.get(id)
                    if (!row) {
                        if (displayed) {
                            // Matching only needs the terminal display columns, never the conditional maps.
                            row = { lines, displayed, probability: 0 }
                        } else {
                            const rawValues = totals.map((n, i) => n / lines[i].scale)
                            const normalTags = lines.map((s, i) => ({ name: s.name, value: displayValue(s.key, rawValues[i]) }))
                            row = { rawValues, normalTags, probability: 0 }
                        }
                        outcomes.set(id, row)
                    }
                    const mass = start.probability * count / suffixDenominator
                    row.probability += probability * mass
                    if (!displayedOnly) conditional.set(row, (conditional.get(row) ?? 0) + mass)
                }
            }
            result.next.push({ name: stat.name, increment: tier / stat.scale, probability, conditional })
        }
    }
    result.outcomes = [...outcomes.values()]
    return result
}
