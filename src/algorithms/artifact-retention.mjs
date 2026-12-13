import { createCompetitionAnalyzer } from './artifact-competition.mjs'
import { constrained, ruleMatches } from './artifact-reserves.mjs'

export const marks = { core:'核心保留', keep:'建议保留', trial:'建议试强化', wait:'暂时观望', clean:'建议清理' }
export const strategies = {
    safe:{label:'保守',clean:1,trial:30},
    balanced:{label:'均衡',clean:5,trial:20},
    active:{label:'激进',clean:10,trial:15},
}

export function changeMarks(state, ids, value) {
    const manual = {...state.manual}
    for (const id of ids) {
        if (value) manual[id] = value
        else delete manual[id]
    }
    return {...state,manual,undo:{...state.manual}}
}
export function undoMarks({undo,...state}) {
    return {...state,manual:undo}
}

function protection(item,{owners,manual,policy}) {
    if (owners[item.id]) return '当前穿戴 · ' + owners[item.id]
    if (item.omit) return '已锁定'
    if (manual?.[item.id] === 'protect') return '手动保护'
    if (policy.protectedIds.includes(item.id)) return '重要配装'
    if (policy.exceptions.some(rule => ruleMatches(rule,item))) return '保护例外'
}

export function classify(item, entry, request) {
    const {policy,missing,settings} = request
    const protectedBy = protection(item,request)
    if (protectedBy) return {mark:'core',reason:protectedBy}
    if (!entry) return {mark:'wait',reason:'词条与强化等级不符，无法分析'}
    const {rows,scarcity,probability} = entry
    const qualified = rows.find(r => r.line != null && r.current >= r.line)
    if (qualified) return {mark:'keep',reason:'当前达标',basis:qualified}
    const counted = item.level === 20 && !settings.joint?.includes(item.id)
    if (scarcity.rules.some(rule => rule.available - Number(counted) < rule.reserve)) {
        return {mark:'keep',reason:'最低空闲成品储备'}
    }
    const scarce = rows.find(r => r.shortage)
    if (scarce) return {mark:'keep',reason:'储备不足',basis:scarce}
    if (!rows.length || missing.length || rows.some(r => r.line == null || r.main === '条件适用' || r.review)) {
        return {mark:'wait',reason:missing.length ? '待完善' : '待核对'}
    }
    const basis = rows.reduce((a,b) => a.chance > b.chance ||
        (a.chance === b.chance && a.max-a.line >= b.max-b.line) ? a : b)
    if (item.level < 20 && probability > 0 && probability * 100 + 1e-9 >= policy.trial) {
        return {mark:'trial',reason:'满级达标概率',basis}
    }
    if (probability === 0 || probability * 100 < policy.clean - 1e-9) {
        return {mark:'clean',reason:probability === 0 ? '最佳强化仍未达标' : '低于清理门槛',basis}
    }
    return {mark:'wait',reason:'满级达标概率',basis}
}

export function reviewInventory(request, progress, analyze = createCompetitionAnalyzer()) {
    const {policy,manual={},items,profiles,settings} = request
    if (!(0 <= policy.clean && policy.clean <= policy.trial && policy.trial <= 100)) {
        throw Error('清理门槛不得高于试强化门槛')
    }
    const pending = items.filter(item => manual[item.id] === 'pending').map(item => item.id)
    const joint = [...new Set([...settings.joint || [], ...pending])]
    const input = {...request, settings:{...settings,joint},report:true}
    const {entries} = analyze(input, progress)
    const index = new Map(entries.map(entry => [entry.id,entry]))
    const panel = new Set(profiles.filter(constrained).map(p => p.id))
    const selected = request.ids && new Set(request.ids)
    const records = (selected ? items.filter(a=>selected.has(a.id)) : items).map(item => {
        const entry = index.get(item.id)
        const rows = entry?.rows || []
        const decision = classify(item,entry && {...entry,rows:rows.map(r => panel.has(r.id) ? {...r,review:true} : r)},input)
        const replacements = rows.reduce((n,r) => Math.max(n,r.freeReplacements),0)
        const manualMark = manual[item.id]
        return {id:item.id, ...decision, replacements, manualMark,
            conflict:manualMark === 'pending' && decision.mark !== 'clean',
            probability:entry?.probability ?? null, idle:entry?.scarcity.idle, valid:!!entry,
            fulfilled:item.level===20?rows.filter(r=>r.rank<=3).map(r=>r.name):[],
            targets:item.level===20 ? [] : rows.map(({id,name,style,rank,third,top3,gainThird,shortage})=>
                ({id,name,style,rank,third,top3,gainThird,shortage})),
            actors:[...new Set(rows.map(r=>r.name))]}
    })
    return {records,missing:request.missing, pending}
}

// Rebuild the competition pools after every restoration. An excluded piece cannot
// stand in for another, and independent/team pools use stage 3's exclusive allocation.
export function previewRemoval(request, ids, progress, analyze = createCompetitionAnalyzer()) {
    const steps = removalSteps(request,ids)
    let step = steps.next()
    while (!step.done) step = steps.next(reviewInventory(step.value,progress,analyze))
    return step.value
}

// Each round needs one consistent verdict across all slots. Both the serial
// caller and the parallel UI feed this same coordinator completed reports.
export function* removalSteps(request,ids) {
    const report = yield request
    const candidates = new Set(ids)
    const withdrawn = []
    const byId = new Map(request.items.map(item=>[item.id,item]))
    const actors = new Set()
    for (const record of report.records) {
        if (!candidates.has(record.id)) continue
        if (record.mark !== 'clean' || record.manualMark) {
            withdrawn.push({id:record.id,reason:record.manualMark || record.reason})
            candidates.delete(record.id)
        }
        for (const name of record.actors) actors.add(name)
    }
    for (const id of candidates) if (!byId.has(id)) candidates.delete(id)
    const conflicts = new Set(report.records.filter(r=>r.conflict).map(r=>r.id))
    while (candidates.size) {
        const joint = [...new Set([...(request.settings.joint || []),...candidates])]
        const next = yield {...request,settings:{...request.settings,joint},ids:[...candidates,...report.pending]}
        const risks = next.records.filter(r => (candidates.has(r.id) || r.manualMark === 'pending') &&
            r.mark !== 'clean' && !conflicts.has(r.id))
        if (!risks.length) break
        const atRisk = new Set(risks.map(r=>r.id))
        const options = next.records.filter(r => candidates.has(r.id) && atRisk.has(r.id))
        const restore = (options.length ? options : next.records.filter(r=>candidates.has(r.id)))
            .sort((a,b) => (b.basis?.current ?? 0)-(a.basis?.current ?? 0) || a.id-b.id)[0]
        candidates.delete(restore.id)
        withdrawn.push({id:restore.id,reason:options.length ? restore.reason : '最低空闲成品储备'})
    }
    const removed = new Set([...candidates,...report.pending,...request.settings.joint || []])
    const valid = new Set(report.records.filter(r => r.valid).map(r=>r.id))
    const stock = request.items.filter(item => valid.has(item.id) && item.level===20 &&
        !request.owners[item.id] && !removed.has(item.id))
    const remaining = (request.settings.rules || []).map(rule => ({
        ...rule,available:stock.filter(item=>ruleMatches(rule,item)).length,
    }))
    return {ids:[...candidates], withdrawn, actors:[...actors], remaining, idle:stock.length}
}
