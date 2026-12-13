import {createArtifactBuildTraversal} from '../../beta-data/artifact-build-search.mjs'
import {PANEL_STATS, PANEL_SLOTS, readPanel} from '../../beta-data/panel-search.mjs'
import {matchesSets} from './artifact-score/rules.mjs'
import {dslObjective} from './single-result-comparison.mjs'

export function monaObjective(api,input,objective,infusion) {
    return artifacts=>{
        const panel=readPanel(api,input,artifacts)
        let value,kind=objective
        if (objective==='dsl') value=dslObjective(api,{...input,artifacts},artifacts)
        else if (Object.hasOwn(panel,objective)) value=panel[objective]
        else {
            const analysis=api.CalculatorInterface.get_damage_analysis({...input,artifacts},infusion==='None'?null:infusion)
            value=analysis[objective]?.expectation
            kind=analysis.is_heal?'治疗':analysis.is_shield?'护盾':'伤害'
        }
        if (!Number.isFinite(value)) throw Error('待验证 · '+objective)
        return {value,panel,kind}
    }
}
function evaluate(ctx,gear) {
    const {value,panel,kind}=ctx.measure(gear)
    const gaps=[]
    if (!matchesSets(gear,ctx.mode)) gaps.push('套装')
    for (const a of gear) {
        if (ctx.forbidden?.has(a.id)) gaps.push('占用 #'+a.id)
        if (ctx.mains?.[a.slot]?.length && !ctx.mains[a.slot].includes(a.main_stat[0])) gaps.push('主词条 #'+a.id)
    }
    for (const {key,label,percent} of PANEL_STATS) {
        const bound=ctx.bounds[key]
        if (!bound) continue
        const delta=panel[key]<bound.min ? bound.min-panel[key] : panel[key]>bound.max ? bound.max-panel[key] : 0
        if (Math.abs(delta)>1e-9) gaps.push(label+' '+(percent?(delta*100).toFixed(2)+'%':delta.toFixed(2)))
    }
    const ids=gear.map(a=>a.id)
    const borrowed=ids.filter(id=>ctx.borrowed?.[id]).map(id=>ctx.borrowed[id]+' #'+id)
    return {ids,borrowed,value,panel,kind,valid:!gaps.length,gaps}
}
export function contrast(before,after) {
    const gain=before?.valid && after?.valid ? after.value-before.value : null
    const status=!before?.valid && after?.valid?'新增可行配装':!after?.valid?'配装无解':''
    return {before,after,status,gain,percent:gain==null || !before.value?null:gain/Math.abs(before.value)}
}

// Both sides of a comparison enumerate the same eligible stock. Only the
// mandatory slot or the simulated removal differs. Keep one best witness.
export function optimize(ctx,excluded,required) {
    const pools=PANEL_SLOTS.map(slot=>slot===required?.slot ? [required] :
        ctx.items.filter(a=>a.slot===slot && !excluded.has(a.id) && !ctx.forbidden?.has(a.id)))
    if (pools.some(p=>!p.length)) return null
    const legal=pools.map(pool=>pool.filter(a=>!ctx.forbidden?.has(a.id) &&
        (!ctx.mains?.[a.slot]?.length || ctx.mains[a.slot].includes(a.main_stat[0]))))
    const sets=ctx.mode?.Set4 ? [[ctx.mode.Set4,4]] : (ctx.mode?.Set22 || []).map(key=>[key,2])
    const traversal=createArtifactBuildTraversal(legal,sets)
    let best=null,done=0
    traversal.forEach({
        onBuild(gear) {
            const value=evaluate(ctx,gear)
            if (!best || value.gaps.length<best.gaps.length ||
                (value.gaps.length===best.gaps.length && value.value>best.value)) best=value
            ctx.progress?.(++done,traversal.candidateSpace,best)
        },
        onSkipSet(count) {
            done+=count
            ctx.progress?.(done,traversal.candidateSpace,best)
        },
    })
    // Show the violated set, slot or occupancy rule even when no legal leaf exists.
    return best || evaluate(ctx,pools.map(pool=>pool[0]))
}
export function wornComplete(ctx) {
    return ctx.worn.length===PANEL_SLOTS.length && PANEL_SLOTS.every(slot=>ctx.worn.some(a=>a.slot===slot))
}
export function replace(ctx,item) {
    return evaluate(ctx,ctx.worn.map(a=>a.slot===item.slot?item:a))
}
export function comparePiece(ctx,item) {
    const swap=wornComplete(ctx)?contrast(evaluate(ctx,ctx.worn),replace(ctx,item)):{status:'缺少穿戴记录'}
    ctx.snapshot?.({id:item.id,swap})
    const before=optimize(ctx,new Set([item.id]))
    ctx.snapshot?.({id:item.id,swap,search:{before}})
    const after=optimize(ctx,new Set(),item)
    return {id:item.id,worn:ctx.worn.some(a=>a.id===item.id),swap,search:contrast(before,after)}
}
export function aggregateReturns(rows,threshold) {
    let feasible=0,positive=0,equal=0,target=0,expected=0,targetGain=0
    for (const {probability:p,valid,gain,percent} of rows) {
        if (!valid) continue
        feasible+=p
        if (gain===0) equal+=p
        if (gain>0) {
            expected+=p*gain
            positive+=p
            if (percent!=null && percent+1e-12>=threshold) {
                target+=p
                targetGain+=p*gain
            }
        }
    }
    return {feasible,positive,equal,target,targetGain,mean:positive?expected/positive:null,expected}
}
export function validateRemoval(contexts,ids,tolerance) {
    const baseline=contexts.map(ctx=>optimize(ctx,new Set()))
    const removed=new Set(ids)
    const check=()=>contexts.map((ctx,i)=>({...contrast(baseline[i],optimize(ctx,removed)),name:ctx.name}))
    const initial=check(),restored=[]
    let final=initial
    while (removed.size) {
        const risk=final.find(row=>!row.before?.valid || !row.after?.valid ||
            (row.percent==null?row.gain<0:row.percent < -tolerance-1e-12))
        if (!risk) break
        const id=risk.before?.ids.find(id=>removed.has(id)) ?? removed.values().next().value
        removed.delete(id)
        restored.push({id,name:risk.name,reason:!risk.before?.valid?'待验证':risk.status || '收益损失'})
        final=check()
    }
    return {initial,final,ids:[...removed],restored}
}
