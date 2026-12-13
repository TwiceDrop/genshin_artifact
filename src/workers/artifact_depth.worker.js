import {distribute} from '../algorithms/artifact-reserves.mjs'
import {profileStock} from '../algorithms/artifact-competition-pools.mjs'
import {useMona} from '../wasm/mona'
import {convertArtifact,convertArtifactName,convertArtifactStatName} from '../utils/converter'
import {deriveSingleTeamContext} from '../algorithms/single-team-context.mjs'
import {singleSearchArtifactConfig} from '../algorithms/single-artifact-effects.mjs'
import {createCompetitionAnalyzer} from '../algorithms/artifact-competition.mjs'
import {enhancementOutcomes} from '../algorithms/artifact-enhancement.mjs'
import {identity} from '../algorithms/artifact-match.mjs'
import {PANEL_STATS} from '../../beta-data/panel-search.mjs'
import {aggregateReturns,comparePiece,contrast,monaObjective,optimize,replace,validateRemoval,wornComplete} from '../algorithms/artifact-depth.mjs'

const competition=createCompetitionAnalyzer()
function context(api,request,entry,index,progress,snapshot) {
    const {preset:p,role,name,wear,profile}=entry
    const {settings,owners,items,presets,objective,recharge}=request
    const raw=new Map(items.map(a=>[a.id,a]))
    const actor=identity(role)
    const worn=wear.map(id=>raw.get(id)).filter(Boolean)
    const target_function={...p.targetFunction,use_dsl:p.useDSL ?? p.targetFunction?.use_dsl,
        dsl_source:p.dslSource ?? p.targetFunction?.dsl_source}
    if (objective==='dsl' && !target_function.dsl_source) throw Error('待验证 · DSL')
    const base={character:p.character,weapon:p.weapon,target_function,
        buffs:(p.buffs||[]).filter(b=>!b.lock).map(({lock,id,...b})=>b),
        equipped_artifact_ids:wear,artifacts:worn.map(convertArtifact),
        team_effects:{stellar_mode:p.teamContextStellarMode?'stellar':'ordinary'}}
    const team=deriveSingleTeamContext(api,base,p.teamContext,presets,id=>raw.get(id),convertArtifact)
    if (team.issues.length) throw Error(team.issues.join(' '))
    const input={character:p.character,weapon:p.weapon,target_function,enemy:p.enemy,skill:p.skill,buffs:team.buffs,
        ...(p.teamContext?.length && {team_context:team.team_context}),
        artifact_config:p.artifactEffectMode==='auto'?singleSearchArtifactConfig(p.singleConfig,p.character.name,team.buffs,team.sources):p.singleConfig}
    const c=p.constraint
    const required=(c?.setNames||[]).map(convertArtifactName)
    const mode=required.length===1?{Set4:required[0]}:required.length===2?{Set22:required}:'Any'
    const bounds=Object.fromEntries(PANEL_STATS.map(({key,presetMinimum})=>[key,{
        min:c?.[presetMinimum],max:c?.panelMax?.[key],...p.panelSearch?.bounds?.[key],
    }]))
    if (recharge!=null) bounds.recharge.min=recharge/100
    const mains={Sand:p.filter?.sandMainStats?.map(convertArtifactStatName),
        Goblet:p.filter?.gobletMainStats?.map(convertArtifactStatName),Head:p.filter?.headMainStats?.map(convertArtifactStatName)}
    const forbidden=new Set([...(settings.joint||[]),...(p.teamContext||[]).flatMap(t=>presets[t.presetName]?.item.artifactIds||[])])
    const borrowed={}
    for (const item of items) {
        const owner=owners[item.id]
        const assigned=index.get(item.id)?.allocation
        if (owner && identity(owner)!==actor) {
            borrowed[item.id]=owner
            if (settings.mode==='hold' || (settings.mode==='protect' && settings.protected.some(n=>identity(n)===identity(owner)))) forbidden.add(item.id)
        }
        if (['independent','team'].includes(settings.mode) && (assigned!==actor || borrowed[item.id])) forbidden.add(item.id)
    }
    return {name,role,profile,worn:worn.map(convertArtifact),items:items.map(convertArtifact),mode,bounds,mains,
        forbidden,borrowed,progress,snapshot,measure:monaObjective(api,input,objective,p.infusion)}
}

function future(ctx,item,baseline,request,progress) {
    if (!request.rebuild && !wornComplete(ctx)) return null
    const plan=enhancementOutcomes(item)
    // Preserve the probability of each hidden path but give the calculator
    // the same displayed totals as importing this +20 result from GOOD.
    const values=new Map(),measurements=new Map()
    let i=0
    for (const row of plan.outcomes) {
        const signature=JSON.stringify(row.normalTags)
        if (!measurements.has(signature)) {
            const a=convertArtifact({...item,level:20,mainTag:plan.mainTag,normalTags:row.normalTags})
            const build=request.rebuild?optimize({...ctx,progress:null},new Set(),a):replace(ctx,a)
            measurements.set(signature,build && {valid:build.valid,value:build.value,recharge:build.panel.recharge})
        }
        const after=measurements.get(signature)
        const {gain,percent}=contrast(baseline,after)
        values.set(row,{valid:!!after?.valid,gain,percent,probability:row.probability,recharge:after?.recharge})
        progress(++i,plan.outcomes.length)
    }
    const summarize=rows=>{
        const values=Array.from(rows)
        const a=aggregateReturns(values,request.threshold/100)
        if (!baseline?.valid) Object.assign(a,{positive:null,equal:null,target:null,expected:null,mean:null})
        if (request.objective==='recharge' && request.recharge!=null) {
            a.target=a.feasible
            a.targetGain=values.reduce((n,row)=>row.valid?n+row.probability*Math.max(0,row.recharge-(baseline?.panel.recharge ?? request.recharge/100)):n,0)
        }
        return a
    }
    return {...summarize(values.values()),next:plan.next.map(({conditional,...branch})=>({...branch,
        ...summarize(Array.from(conditional,([r,probability])=>({...values.get(r),probability}))),
    }))}
}

self.onmessage=async({data:{id,request}})=>{
    let last=0,partial
    function snapshot(value) {
        partial=value
        self.postMessage({id,type:'progress',progress:{done:0,total:0,partial}})
    }
    function progress(done,total,best) {
        if (performance.now()-last<200) return
        last=performance.now()
        self.postMessage({id,type:'progress',progress:{done,total,best,partial}})
    }
    try {
        const api=await useMona()
        const report=competition({...request,report:true,ids:['independent','team'].includes(request.settings.mode)?null:request.ids})
        const index=new Map(report.entries.map(row=>[row.id,row]))
        // Finished pieces use stage 3's distribution. Reserve each unassigned
        // piece for one actor as well, including unfinished candidates.
        if (['independent','team'].includes(request.settings.mode)) {
            const {settings,profiles,items,sets,owners}=request
            const seeds=items.filter(a=>a.level<20 && index.has(a.id) && !settings.joint.includes(a.id))
            for (const position of new Set(seeds.map(a=>a.position))) {
                const slot=seeds.filter(a=>a.position===position)
                const prepared=new Map()
                const stocks=profiles.map(p=>profileStock(p,slot,sets,owners,prepared))
                const allocations=distribute(stocks,profiles,settings)
                for (const [id,actor] of allocations) index.get(id).allocation=actor
            }
        }
        const contexts=request.entries.map(entry=>context(api,request,entry,index,progress,snapshot))
        const result=request.removal?validateRemoval(contexts,request.ids,request.tolerance/100):
            contexts.flatMap(ctx=>request.ids.map(id=>{
                const raw=request.items.find(a=>a.id===id)
                const row=index.get(id)?.rows.find(r=>r.id===ctx.profile)
                const piece=convertArtifact(raw)
                function swap() {
                    if (!wornComplete(ctx)) return {status:'缺少穿戴记录'}
                    ctx.measureBase??=replace(ctx,ctx.worn[0])
                    return contrast(ctx.measureBase,replace(ctx,piece))
                }
                const r=request.onlySwap?{id,swap:swap(),worn:ctx.worn.some(a=>a.id===id)}:comparePiece(ctx,piece)
                const result={...r,name:ctx.name,role:ctx.role,chance:row?.chance,line:row?.line}
                snapshot(result)
                if (raw.level<20 && index.has(id)) result.future=future(ctx,raw,(request.rebuild?r.search:r.swap)?.before,request,progress)
                return result
            }))
        self.postMessage({type:'result',id,result})
    } catch(error) {
        self.postMessage({type:'error',id,error:{message:error.message,stack:error.stack}})
    }
}
