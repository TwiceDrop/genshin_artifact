import { canonical } from './artifact-score/cache.mjs'
import { rankingContext, scoreEvaluator, toScoreArtifact } from './artifact-score/score.mjs'
import { enhancementOutcomes, maxRoll } from './artifact-enhancement.mjs'

// The warehouse ranks a piece on its own. Its main stat type and slot stay
// fixed, so the exact same miao evaluator can score all terminal outcomes.
function pieceScorer(item, mode) {
    if (mode.weights) {
        const factors = Object.fromEntries(Object.entries(mode.weights).map(([key, value]) => [key, value / maxRoll[key]]))
        return (piece, raw) => piece.normalTags.reduce((n, t, i) => n + raw[i] * (factors[t.name] ?? 0), 0)
    }
    const evaluator = scoreEvaluator(rankingContext(mode.character), [toScoreArtifact(item)])
    return piece => evaluator.score(toScoreArtifact(piece))
}

export function probabilityAtLeast(distribution, target) {
    if (distribution[0].score >= target) return 1
    return distribution.reduce((p, row) => row.score >= target ? p + row.probability : p, 0)
}

function summarize(masses) {
    const distribution = Array.from(masses, ([score, probability]) => ({ score, probability }))
        .sort((a, b) => a.score - b.score)
    const min = distribution[0].score, max = distribution.at(-1).score
    const expected = min === max ? min : distribution.reduce((n, r) => n + r.score * r.probability, 0)
    return { min, max, expected, distribution }
}

function accumulate(map, score, probability) {
    map.set(score, (map.get(score) ?? 0) + probability)
}

// A scorer takes warehouse-shaped pieces. It has no access to path counts
// and cannot change the probability of an upgrade.
export function scoreOutcomes(item, plan, score) {
    const round = value => Math.round(value * 10) / 10
    const current = round(plan.current.reduce((n, row) => n + score(item, row.rawValues) * row.probability, 0))
    const scores = new Map(), masses = new Map()
    for (const row of plan.outcomes) {
        const value = plan.remaining ? round(score({ ...item, mainTag: plan.mainTag, normalTags: row.normalTags,
            unactivatedTags: [], level: 20 }, row.rawValues)) : current
        scores.set(row, value)
        accumulate(masses, value, row.probability)
    }
    const next = plan.next.map(({ conditional, ...branch }) => {
        const branchMasses = new Map()
        for (const [row, probability] of conditional) accumulate(branchMasses, scores.get(row), probability)
        return { ...branch, ...summarize(branchMasses) }
    })
    return { current, ...summarize(masses), next, fourth: plan.fourth, remaining: plan.remaining,
        nextLevel: plan.nextLevel, mainTag: plan.mainTag, ambiguous: plan.ambiguous }
}

function enhancementKey(item) {
    return canonical([item.star, item.position, item.level, item.mainTag, item.normalTags, item.unactivatedTags])
}

// Retain only the active piece's full distribution. Suffix counts are shared
// across inventory items, but their terminal states never accumulate in RAM.
export function createPotentialAnalyzer() {
    let previousKey, plan
    return (item, mode) => {
        const key = enhancementKey(item)
        if (key !== previousKey) {
            plan = enhancementOutcomes(item)
            previousKey = key
        }
        return scoreOutcomes(item, plan, pieceScorer(item, mode))
    }
}

export const analyzePotential = createPotentialAnalyzer()

export function analyzePotentialBatch(items, mode) {
    const analyze = createPotentialAnalyzer()
    const results = new Map()
    return items.map(item => {
        // A batch uses a single scoring mode. Ignore IDs, locks and ownership.
        const key = item.setName + ':' + enhancementKey(item)
        if (results.has(key)) return structuredClone(results.get(key))
        const result = analyze(item, mode)
        results.set(key, result)
        return result
    })
}
