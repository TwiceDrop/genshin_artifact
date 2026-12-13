import {scoreOutcomes} from './artifact-potential.mjs'
import {enhancementOutcomes} from './artifact-enhancement.mjs'
import {profileContext} from './artifact-match-profiles.mjs'
import {scoreEvaluator,toScoreArtifact} from './artifact-score/score.mjs'

// Five-star, standard enhancement, no multiplier. KQM Artifacts Guide, EXP table.
const xp=[3000,3725,4425,5150,5900,6675,7500,8350,9225,10125,11050,12025,13025,15150,17600,20375,23500,27050,31050,35575]
const sum=n=>xp.slice(0,n).reduce((a,b)=>a+b,0)
export function cost(current,within) {
    const level=Math.min(20,(Math.floor(current/4)+1)*4)
    const spent=sum(current)+(within??0)
    return {level,next:sum(level)-spent,full:sum(20)-spent,spent,estimated:within==null}
}
export function progressMax(level) {return xp[level]-1}
export function action(probability,trial,reached,level) {
    if(reached)return '已达到目标'
    if(probability<=0 || probability*100+1e-9<trial)return '暂停投入'
    return level===20?'继续至满级':'继续至下一节点'
}
export function topForecast(item,profile,third) {
    const evaluator=scoreEvaluator(profileContext(profile),[toScoreArtifact(item)])
    const result=scoreOutcomes(item,enhancementOutcomes(item),a=>evaluator.score(toScoreArtifact(a)))
    function summarize(distribution) {
        let target=0,expected=0
        for (const {score,probability} of distribution) if (third==null || score>=third) {
            target+=probability
            expected+=probability*Math.max(0,score-result.current)
        }
        return {target,expected,mean:target?expected/target:null}
    }
    const summary=summarize(result.distribution)
    return {...summary,probability:summary.target,current:result.current,
        next:result.next.map(({name,increment,probability,distribution})=>({name,increment,probability,...summarize(distribution)}))}
}
export function allocate(rows,config) {
    const {xp,mora,saveXp,saveMora,priority,mode}=config
    const covered=new Set(rows.filter(r=>r.reached).map(r=>r.role+'/'+r.position))
    const candidates=rows.filter(r=>r.level<20 && !r.skip && (r.must || (!r.reached && !r.pause))).map(r=>{
        const expense=cost(r.level,r.within)
        const index=priority.indexOf(r.role)
        const deferred=covered.has(r.role+'/'+r.position)
        return {...r,expense,deferred,priority:index<0?priority.length:index}
    })
    candidates.sort((a,b)=>Number(!!b.must)-Number(!!a.must) || a.deferred-b.deferred ||
        a.priority-b.priority || (mode==='gap' && Number(!!b.shortage)-Number(!!a.shortage)) ||
        (mode==='save' && a.expense.next-b.expense.next) ||
        (mode==='gain' && b.expected-a.expected) ||
        b.expected/b.expense.next-a.expected/a.expense.next || b.probability-a.probability || a.id-b.id)
    let used=0
    return candidates.map(r=>{
        const total=used+r.expense.next
        const needsXp=Math.max(0,total+saveXp-xp),needsMora=Math.max(0,total+saveMora-mora)
        const fits=!needsXp && !needsMora
        if(fits)used=total
        return {...r,used,fits,needsXp,needsMora,leftXp:xp-used,leftMora:mora-used}
    })
}
