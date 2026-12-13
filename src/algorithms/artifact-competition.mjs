import { canonical } from './artifact-score/cache.mjs'
import { inspectEnhancement } from './artifact-enhancement.mjs'
import { affinity, createMatcher, identity } from './artifact-match.mjs'
import { profileStock, poolIndex, statistics, thresholds, typeKey } from './artifact-competition-pools.mjs'
import { constrained, distribute, replacements, reserveIndex, usable } from './artifact-reserves.mjs'

function buildSlot(items, profiles, sets, owners, settings) {
    const excluded = new Set(settings.joint)
    const finished = items.filter(a => a.level === 20 && !excluded.has(a.id))
    const prepared = new Map()
    const stocks = profiles.map(p => profileStock(p,finished,sets,owners,prepared))
    const assigned = distribute(stocks,profiles,settings)
    const equipped = items.filter(a => owners[a.id])
    const indices = profiles.map((profile,i) => {
        const actor = identity(profile.name)
        const worn = equipped.find(a => identity(owners[a.id]) === actor)
        const wornScore = worn && profileStock(profile,[worn],sets,owners,prepared)[0]
        const pools = poolIndex(stocks[i], row => usable(row,profile.name,assigned,settings))
        return { profile, pools, wornScore }
    })
    return { indices, assigned, items, summaries:new Map(), scopes:new Map() }
}

function viewFor(index, item, sets, settings) {
    const { profile, pools, wornScore } = index
    const fit = affinity(profile,item,sets[item.setName])
    if (!fit.eligible) return null
    const mixed = settings.mixed && fit.main !== '条件适用' && !constrained(profile)
    const main = mixed ? '*' : item.mainTag.name
    const set = pools(item.setName, main, item.id)
    const off = pools('*', main, item.id)
    const exact = mixed ? pools(item.setName,item.mainTag.name,item.id) : set
    const useSet = settings.pool === 'set' || (settings.pool !== 'off' && fit.rank > 1)
    const pool = useSet ? set : off
    const reference = thresholds(pool,settings.keep ?? 5,settings.minimum)
    const worn = wornScore && (wornScore.item.mainTag.name === item.mainTag.name ||
        (mixed && wornScore.fit.main !== '条件适用')) ? wornScore.score : null
    return { profile, set, off, pool, exact, reference:{ ...reference, worn, useSet, mixed,
        separate:!!settings.mixed && !mixed, fit:fit.set, main:fit.main } }
}

function evaluateItem(slot, item, request, match, detail, compare = detail) {
    const { settings, sets } = request
    const contexts = slot.indices.map(i => viewFor(i,item,sets,settings)).filter(Boolean)
    let result
    if (!detail && item.level === 20 && contexts.every(c => c.exact.self)) {
        // The +20 distribution has a single outcome already scored in the index.
        result = { remaining:0, ceiling:Object.fromEntries(item.normalTags.map(t => [t.name,t.value])),
            rows:contexts.map(({ profile,exact,reference }) => {
                const { score, weights } = exact.self
                return { current:score, min:score, max:score, expected:score, weights, id:profile.id,
                    chance:Number(reference.line != null && score >= reference.line), distribution:[{score,probability:1}] }
            }) }
    } else {
        const targets = contexts.map(c => ({ ...c.profile, target:c.reference.line ?? Infinity }))
        result = match(item,sets[item.setName],targets,{ competition:true, bestProfile:detail ? request.profileId : undefined })
    }
    // The +20 fast path has exactly one terminal event, including ties.
    if (!detail && item.level === 20) result.probability = Number(result.rows.some(row => row.chance === 1))
    const rows = result.rows.map((row,i) => {
        const { profile, set, off, pool, exact, reference } = contexts[i]
        const dominance = compare && replacements(profile,item,row,result.ceiling,exact,detail)
        return { id:profile.id, name:profile.name, style:profile.style, setRank:set.rank(row.current), offRank:off.rank(row.current),
            sameRank:exact.rank(row.current), stock:pool.stock, allocation:slot.assigned.get(item.id), effective:row.effective, maxUpgrades:row.maxUpgrades,
            upgrades:row.upgrades, remaining:result.remaining, ...statistics(row,pool,reference), ...dominance }
    })
    return { rows, probability:rows.some(r => r.line != null) ? result.probability : null, contexts, result }
}

function poolDetail(slot, candidate, view, request, match, progress) {
    const { pool, profile } = view
    const competitors = pool.all.map(r => ({
        item:r.item, score:r.score, owner:r.owner, rank:pool.rank(r.score),
        available:pool.available(r.item.id), allocation:slot.assigned.get(r.item.id),
    })).filter(r => r.item.id !== candidate.id)
    const seeds = []
    const waiting = slot.items.filter(item => item.level < 20 && typeKey(item) === typeKey(candidate))
    for (const [i,item] of waiting.entries()) {
        const evaluation = evaluateItem({ ...slot, indices:slot.indices.filter(index => index.profile.id === profile.id) },
            item,request,match,false)
        const row = evaluation.rows[0]
        if (!slot.scopes.has(item.id)) {
            const possible = match(item,request.sets[item.setName],slot.indices.map(index => index.profile), { detail:false })
            slot.scopes.set(item.id,possible.count)
        }
        seeds.push({ ...row, item, owner:request.owners[item.id], initial:evaluation.result.initialEffective,
            scope:slot.scopes.get(item.id) })
        progress?.(i+1,waiting.length)
    }
    seeds.sort((a,b) => b.expected-a.expected || b.max-a.max || a.item.id-b.item.id)
    seeds.forEach((s,i) => { s.seedRank = i && seeds[i-1].expected === s.expected ? seeds[i-1].seedRank : i+1 })
    return { competitors, seeds }
}

const cutoffs = { rank:-1, setRank:-1, offRank:-1, expectedRank:-1, bestRank:-1,
    chance:1, beatBest:1, topN:1, dominant:1, freeReplacements:1, freeDominant:1 }
function filtered(rows, scarcity, filter) {
    if (!rows.length && !filter.reserve && filter.sort !== 'gap') return null
    if (filter.reserve === 'short' && !(scarcity.gap < 0)) return null
    if (filter.reserve === 'extra' && !(scarcity.gap > 0)) return null
    const none = rows.length > 0 && rows.every(r => r.chance === 0)
    const weak = rows.length > 0 && rows.every(r => r.line != null && r.max < r.line)
    if ((filter.none && !none) || (filter.weak && !weak)) return null
    const checks = Object.entries(cutoffs).filter(([k]) => filter[k] != null)
    const matches = rows.filter(row => (!filter.shortage || row.shortage) && checks.every(([k,dir]) =>
        filter[k] == null || (row[k] != null && dir * (row[k]-filter[k]) >= -1e-9)))
    if (!matches.length && (rows.length || filter.shortage || checks.length)) return null
    const sort = filter.sort
    if (sort === 'shortage') return { value:Number(rows.some(r => r.shortage)) }
    const values = matches.map(r => r[sort]).filter(v => v != null)
    if (sort === 'gap') return { value:scarcity.gap }
    if (sort === 'none' || sort === 'weak') return { value:Number(sort === 'none' ? none : weak) }
    return { value:values.length ? (cutoffs[sort] === -1 ? Math.min(...values) : Math.max(...values)) : null }
}

// Filter/sort changes reuse scalar summaries only. Never retain distributions
// or the terminal outcome arrays for an entire inventory.
function batchResult(slot,item,request,match,compare) {
    const cached = slot.summaries.get(item.id)
    if (cached && (!compare || cached.compare)) return cached
    const result = evaluateItem(slot,item,request,match,false,compare)
    const rows = result.rows.map(r => ({
        id:r.id, name:r.name, style:r.style, current:r.current, expected:r.expected, total:r.total,
        third:r.third, top3:r.top3, gainThird:r.gainThird, useSet:r.useSet, main:r.main, nth:r.nth, allocation:r.allocation,
        rank:r.rank, setRank:r.setRank, offRank:r.offRank, expectedRank:r.expectedRank, bestRank:r.bestRank,
        chance:r.chance, beatBest:r.beatBest, topN:r.topN, dominant:r.dominant, freeDominant:r.freeDominant,
        freeReplacements:r.freeReplacements, shortage:r.shortage, line:r.line, max:r.max,
    }))
    const summary = {rows,compare,probability:result.probability}
    slot.summaries.set(item.id,summary)
    return summary
}

export function createCompetitionAnalyzer() {
    const match = createMatcher()
    const slots = new Map()
    let account
    return (request, progress) => {
        const { items, sets, settings, owners, id, filter = {} } = request
        if (account !== request.account) {
            slots.clear()
            account = request.account
        }
        // A selected role only narrows the results. Keep other actors in the allocation queues.
        const allocate = settings.mode === 'team' || settings.mode === 'independent'
        const profiles = request.profiles.filter(p => (settings.mode !== 'team' || settings.team.includes(p.name))
            && (allocate || !filter.name || p.name === filter.name))
        const valid = [], invalid = []
        for (const item of items) {
            if (item.star !== 5) continue
            try {
                inspectEnhancement(item)
                valid.push(item)
            } catch (error) {
                if (error.message !== '词条与强化等级不符，无法分析' || item.id === id) throw error
                invalid.push(item.id)
            }
        }
        const reserves = reserveIndex(valid,owners,settings)
        const grouped = new Map()
        for (const item of valid) {
            if (!grouped.has(item.position)) grouped.set(item.position,[])
            grouped.get(item.position).push(item)
        }
        const only = id != null ? new Set([id]) : request.ids && new Set(request.ids)
        const selected = []
        const count = only?.size ?? valid.length
        let done = 0
        const scoring = canonical([settings.minimum,settings.keep,settings.mixed,settings.pool])
        const compare = ['dominant','freeDominant'].some(key => filter[key] != null || filter.sort === key)
        const config = canonical([profiles,sets,settings.mode,settings.team,settings.priority,settings.protected,settings.joint])
        for (const [position,group] of grouped) {
            if (only && !group.some(a => only.has(a.id))) continue
            const stamp = canonical(group.map(a => [a.id,a.setName,a.level,a.mainTag,a.normalTags,a.unactivatedTags,owners[a.id]]))
            let slot = slots.get(position)
            if (slot?.stamp !== stamp || slot.config !== config) {
                slot = { ...buildSlot(group,profiles,sets,owners,settings), stamp, config }
                slots.set(position,slot)
            }
            if (slot.scoring !== scoring) {
                slot.summaries.clear()
                slot.scoring = scoring
            }
            for (const item of group) {
                if (only && !only.has(item.id)) continue
                const scarcity = reserves(item)
                if (id != null) {
                    const { rows, contexts, probability } = evaluateItem(slot,item,request,match,true)
                    const index = rows.findIndex(r => r.id === request.profileId)
                    const detail = index < 0 ? {} : poolDetail(slot,item,contexts[index],request,match,progress)
                    const actors = new Set(rows.map(r => identity(r.name)))
                    const free = new Set(rows.flatMap(r => r.freeIds))
                    const qualified = new Set()
                    for (const c of contexts) for (const r of c.exact.all) {
                        if (r.score >= c.profile.target) qualified.add(r.item.id)
                    }
                    return { rows, probability, scarcity:{ ...scarcity, qualified:qualified.size, actors:actors.size,
                        demand:['independent','team'].includes(settings.mode) ? actors.size : Number(actors.size>0) },
                        owner:owners[id], allocation:slot.assigned.get(id),
                        freeDominant:rows.some(r => !r.review) ? free.size : null, invalid:invalid.length, ...detail }
                }
                const {rows,probability} = batchResult(slot,item,request,match,compare)
                if (request.report) selected.push({id:item.id, rows, probability, scarcity, allocation:slot.assigned.get(item.id)})
                else {
                    const result = filtered(filter.name ? rows.filter(row => row.name === filter.name) : rows,scarcity,filter)
                    if (result) selected.push({ id:item.id, ...result })
                }
                if (++done % 4 === 0 || done === count) progress?.(done,count)
            }
        }
        if (request.report) return {entries:selected, invalidIds:invalid}
        if (filter.sort) selected.sort((a,b) => (a.value == null) - (b.value == null)
            || (filter.desc ? -1 : 1) * (a.value - b.value) || a.id - b.id)
        return { ids:selected.map(r => r.id), invalid:invalid.length }
    }
}
