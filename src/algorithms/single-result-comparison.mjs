import {damageComparison} from './damage-comparison.mjs'
import {visibleDamageReactionKeys} from './reaction-labels.mjs'

// A history row stores gear, not a previously measured skill. Both analyses must
// be evaluated with today's skill/options; an infusion or heal change may still
// produce different kinds of hits from the two equipment sets.
export function sameHitBaseline(analysis, baseline, reaction) {
    if (!visibleDamageReactionKeys(analysis).includes(reaction) || !visibleDamageReactionKeys(baseline).includes(reaction)) return null
    if (Boolean(analysis.is_heal) !== Boolean(baseline.is_heal) || analysis.element !== baseline.element) return null
    return baseline[reaction].expectation
}

export function changedAffixes(oldItem, newItem) {
    const lines=[]
    if(oldItem?.mainTag.name!==newItem?.mainTag.name || oldItem?.mainTag.value!==newItem?.mainTag.value)
        lines.push({kind:'主词条',old:oldItem?.mainTag,now:newItem?.mainTag})
    const previous=new Map((oldItem?.normalTags||[]).map(t=>[t.name,t]))
    const current=new Map((newItem?.normalTags||[]).map(t=>[t.name,t]))
    for(const name of new Set([...previous.keys(),...current.keys()])) {
        const old=previous.get(name),now=current.get(name)
        if(old?.value!==now?.value)lines.push({kind:'副词条',old,now})
    }
    return lines
}

// 一行变动词条是多了还是少了：同一词条比数值，新增算多、消失算少；主词条换了种类无从比较。
export function affixTrend({old,now}) {
    if(!old&&now)return 'up'
    if(old&&!now)return 'down'
    if(!old||!now||old.name!==now.name)return ''
    return now.value>old.value?'up':now.value<old.value?'down':''
}

export function percentChange(value,baseline) {
    if(!Number.isFinite(value)||!Number.isFinite(baseline)||baseline===0)return ''
    return damageComparison(value,baseline).percent
}
export const displayScore = n => Number.isFinite(n)?n.toLocaleString('zh-CN',{maximumFractionDigits:2}):'—'

