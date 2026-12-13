import { affinity } from './artifact-match.mjs'
import { profileContext } from './artifact-match-profiles.mjs'
import { scoreEvaluator, toScoreArtifact } from './artifact-score/score.mjs'

export const byScore = (a,b) => b.score - a.score || a.item.id - b.item.id
export const typeKey = item => [item.position, item.mainTag.name, item.setName].join('/')

// Sorted once per profile and slot. Lookups subtract the evaluated piece
// without copying the pool or shifting the ranks of ties.
function higher(list, value, equal = false) {
    let lo = 0, hi = list.length
    while (lo < hi) {
        const mid = (lo + hi) >>> 1
        if (list[mid].score > value || (equal && list[mid].score === value)) lo = mid + 1
        else hi = mid
    }
    return lo
}

function board(rows) {
    const positions = new Map(rows.map((r,i) => [r.item.id,i]))
    const free = rows.filter(r => !r.owner)
    return id => {
        const index = positions.get(id) ?? Infinity
        const self = rows[index]
        const at = n => rows[n > index ? n : n - 1]?.score ?? null
        const rank = value => 1 + higher(rows, value) - Number(self?.score > value)
        const freeAtLeast = value => higher(free, value, true) - Number(!self?.owner && self?.score >= value)
        return { rows, at, rank, freeAtLeast, available:key => positions.has(key), size: rows.length - Number(!!self),
            idle: free[free[0]?.item.id === id ? 1 : 0]?.score ?? null }
    }
}

export function profileStock(profile, items, sets, owners, prepared = new Map()) {
    const context = profileContext(profile)
    const evaluators = new Map()
    const rows = []
    for (const item of items) {
        const fit = affinity(profile, item, sets[item.setName])
        if (!fit.eligible) continue
        if (!prepared.has(item)) prepared.set(item, {
            a:toScoreArtifact(item), attrs:Object.fromEntries(item.normalTags.map(t => [t.name,t.value])),
        })
        const { a, attrs } = prepared.get(item)
        if (!evaluators.has(a.mainKey)) evaluators.set(a.mainKey, scoreEvaluator(context, [a]))
        const evaluator = evaluators.get(a.mainKey)
        const score = Math.round(evaluator.score(a) * 10) / 10
        rows.push({ item, score, fit, attrs, weights:evaluator.weights, owner: owners[item.id] })
    }
    return rows.sort(byScore)
}

export function poolIndex(stock, available) {
    const groups = new Map()
    function add(key, r) {
        if (!groups.has(key)) groups.set(key, [])
        groups.get(key).push(r)
    }
    for (const r of stock) {
        const { setName, mainTag } = r.item
        for (const set of [setName, '*']) {
            add(set + '/' + mainTag.name, r)
            if (r.fit.main !== '条件适用') add(set + '/*', r)
        }
    }
    const tables = new Map()
    return (set, main, id) => {
        const key = set + '/' + main
        if (!tables.has(key)) {
            const all = groups.get(key) || []
            tables.set(key, { all, ids:new Map(all.map(r => [r.item.id,r])), view: board(all.filter(available)) })
        }
        const { all, ids, view } = tables.get(key)
        return { ...view(id), all, self:ids.get(id), stock:all.length - Number(ids.has(id)) }
    }
}

export function thresholds(pool, keep, minimum) {
    const nth = pool.at(keep)
    const line = minimum == null ? nth : Math.max(minimum, nth ?? minimum)
    return { best:pool.at(1), third:pool.at(3), fifth:pool.at(5), tenth:pool.at(10),
        idle:pool.idle, keep, nth, line, shortage:nth === null, total:pool.size }
}

export function statistics(row, pool, reference) {
    const { best, idle, worn, keep, line } = reference
    const rank = pool.rank(row.current)
    let gainThird = 0, expectedRank = 0, top3 = 0, top5 = 0, top10 = 0, topN = 0
    const comparisons = [best, idle, worn].map(score => ({ score, chance:0, gain:0 }))
    for (const { score, probability:p } of row.distribution) {
        const place = pool.rank(score)
        expectedRank += p * place
        if (place <= 3) {
            top3 += p
            gainThird += p * Math.max(0, score - row.current)
        }
        if (place <= 5) top5 += p
        if (place <= 10) top10 += p
        if (place <= keep) topN += p
        for (const target of comparisons) {
            if (target.score != null && score > target.score) {
                target.chance += p
                target.gain += p * (score - target.score)
            }
        }
    }
    const [a,b,c] = comparisons
    return { ...reference, current:row.current, expected:row.expected, min:row.min, max:row.max,
        rank, better:rank-1, expectedRank, bestRank:pool.rank(row.max), worstRank:pool.rank(row.min),
        top3, gainThird, top5, top10, topN, gap:line == null ? null : row.current-line, chance:line == null ? null : row.chance,
        beatBest:best == null ? null : a.chance, beatIdle:idle == null ? null : b.chance, beatWorn:worn == null ? null : c.chance,
        gainBest:best == null ? null : a.gain, gainIdle:idle == null ? null : b.gain, gainWorn:worn == null ? null : c.gain,
        freeReplacements:pool.freeAtLeast(row.current) }
}
