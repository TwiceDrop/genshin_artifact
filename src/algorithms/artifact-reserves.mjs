import { byScore, typeKey } from './artifact-competition-pools.mjs'
import { identity } from './artifact-match.mjs'
import { weightKey } from './artifact-match-profiles.mjs'

// One queue per actual character, pooling mutually exclusive builds. Each
// round exhausts the ordered list of characters before anyone gets another.
export function distribute(stocks, profiles, settings) {
    const assigned = new Map()
    if (!['independent','team'].includes(settings.mode)) return assigned
    const queues = new Map()
    for (const [index,p] of profiles.entries()) {
        const actor = identity(p.name)
        if (!queues.has(actor)) queues.set(actor, new Map())
        const best = queues.get(actor)
        for (const row of stocks[index]) {
            const id = row.item.id
            if (!best.has(id) || best.get(id).score < row.score) best.set(id, row)
        }
    }
    const order = new Set([...(settings.priority || []).map(identity), ...queues.keys()])
    const active = [...order].filter(actor => queues.has(actor)).map(actor =>
        ({ actor, rows:[...queues.get(actor).values()].sort(byScore), cursor:0 }))
    let changed
    do {
        changed = false
        for (const q of active) {
            while (q.cursor < q.rows.length) {
                const id = q.rows[q.cursor++].item.id
                if (assigned.has(id)) continue
                assigned.set(id,q.actor)
                changed = true
                break
            }
        }
    } while (changed)
    return assigned
}

export function usable(row, name, assigned, settings) {
    const actor = identity(name)
    if (settings.mode === 'independent' || settings.mode === 'team') return assigned.get(row.item.id) === actor
    if (!row.owner || identity(row.owner) === actor) return true
    if (settings.mode === 'hold') return false
    return settings.mode !== 'protect' || !settings.protected.some(n => identity(n) === identity(row.owner))
}

export function constrained(p) {
    return !!(p.minRecharge > 1 || p.minMastery > 0 || p.panelBound)
}

export function ruleMatches(rule, item) {
    return (!rule.slot || rule.slot === item.position) && (!rule.main || rule.main === item.mainTag.name)
        && (!rule.set || rule.set === item.setName) && rule.tags.every(key => item.normalTags.some(t => t.name === key))
}

export function reserveIndex(items, owners, settings) {
    const types = new Map()
    const excluded = new Set(settings.joint)
    const rules = (settings.rules || []).map(rule => {
        const available = items.filter(a => a.level === 20 && !owners[a.id] && !excluded.has(a.id) && ruleMatches(rule,a)).length
        return { ...rule, available, gap:available - rule.reserve }
    })
    for (const a of items) {
        const key = typeKey(a)
        if (!types.has(key)) types.set(key,{total:0,finished:0,seeds:0,worn:0,idle:0,free:0})
        const group = types.get(key)
        group.total++
        if (owners[a.id]) group.worn++
        else group.free++
        if (a.level === 20) {
            group.finished++
            if (!owners[a.id]) group.idle++
        } else group.seeds++
    }
    return item => {
        const matching = rules.filter(rule => ruleMatches(rule,item))
        const gap = matching.length ? Math.min(...matching.map(rule => rule.gap)) : null
        return { ...types.get(typeKey(item)), rules:matching, gap }
    }
}

function attributes(item) {
    return Object.fromEntries(item.normalTags.map(t => [t.name,t.value]))
}

// Test every useful dimension independently. A high score cannot make up
// for a loss of a useful stat. An unresolved panel bound is not a verdict.
export function replacements(profile, candidate, score, ceiling, pool, detail) {
    const review = constrained(profile)
    const current = attributes(candidate)
    const effective = key => score.weights[weightKey(key)] > 0
    const keys = Object.keys(ceiling).filter(effective)
    const ids = [], free = [], peaks = [], bestIds = []
    let available = 0
    if (!review) for (const r of pool.all) {
        if (r.item.id === candidate.id) continue
        const other = r.attrs
        let higher = false, lower = false, higherPeak = false, lowerPeak = false
        for (const key of keys) {
            const v = other[key] || 0
            if (v < (current[key] || 0)) lower = true
            if (v > (current[key] || 0)) higher = true
            if (v < ceiling[key]) lowerPeak = true
            if (v > ceiling[key]) higherPeak = true
        }
        if (lower) continue
        const extra = Object.keys(other).some(key => !(key in ceiling) && effective(key))
        if (higher || extra) {
            ids.push(r.item.id)
            if (pool.available(r.item.id)) {
                available++
                if (!r.owner) free.push(r.item.id)
            }
        }
        if (!lowerPeak && (higherPeak || extra)) peaks.push(r.item.id)
        if (score.bestStats && keys.every(k => (other[k] || 0) >= score.bestStats[k])
            && (extra || keys.some(k => (other[k] || 0) > score.bestStats[k]))) bestIds.push(r.item.id)
    }
    return { review, availableDominant:review ? null : available, dominant:review ? null : ids.length, freeDominant:review ? null : free.length,
        ceilingDominant:review ? null : peaks.length, ...(detail && { dominantIds:ids, freeIds:free, bestIds, bestDominant:review ? null : bestIds.length }) }
}
