// Catalog-wide consistency check. Independent legacy and formula comparisons
// live in compare.mjs and ../native-branches/compare.mjs. This one checks the
// five entry points share the same panels and skill bindings on changed gear.
import {mkdirSync,writeFileSync} from 'node:fs'
import {data,api} from '../runtime.mjs'
import {fixture,chars} from '../interface-audit-7108.mjs'
import {phases,roles as special} from '../native-branches/fixtures.mjs'
import {nativeBatch} from '../native-stream.mjs'
import {visibleDamageReactionKeys} from '../../src/algorithms/reaction-labels.mjs'
const [exe,...selection]=process.argv.slice(2)
if(!exe)throw Error('Pass the path to mona-native')
const roles=Object.keys(chars).filter(n=>!selection.length||selection.includes(n)||selection.includes(chars[n].element))
const near=(x,y)=>Number.isFinite(x)&&Number.isFinite(y)&&Math.abs(x-y)<1e-9*Math.max(1,Math.abs(y))
const errors=[],summary={roles:roles.length,indices:0,profiles:0,branches:0,ranks:0,gains:0}
const root=new URL('../../.cache/test/native-skills/',import.meta.url)
mkdirSync(root,{recursive:true})
for(const role of roles){
  const seen=new Set()
  for(const [phase,opts] of phases[role]??[['default',{}]]){
    const {character,weapon,buffs,artifacts,artifact_config,enemy,skill}=fixture(role)
    if(special.includes(role))character.constellation=6
    if(Object.keys(opts).length)Object.assign(character.params[role],opts)
    const input={character,weapon,buffs,artifacts,artifact_config,enemy}
    const alternate={...artifacts[2],id:6,main_stat:['ElementalMastery',187]}
    const inventory=[...artifacts,alternate]
    const swap=structuredClone(input)
    swap.artifacts[2]=alternate
    const plus=structuredClone(input)
    plus.artifacts[1].sub_stats.push(['ATKPercentage',0.058])
    const issue=reason=>errors.push({role,phase,...reason})
    const fields=skill.config[role]
    const args=fields?'('+JSON.stringify(fields)+')':''
    const expressions=[],declarations=new Map(),requests=[]
    for(const [i,token] of Object.entries(data.skillNames[role])){
      const index=Number(i)
      const legacy=api.CalculatorInterface.get_damage_analysis({...input,skill:{...skill,index}},null)
      for(const branch of visibleDamageReactionKeys(legacy)){
        if(!legacy[branch]?.expectation&&special.includes(role))continue
        if(branch==='aggravate'&&(
          (role==='Mitya'&&(phase==='overload'&&index===11||phase==='steady'&&index===7))||
          (role==='Danica'&&!legacy.normal?.expectation&&!legacy.stellar_detail)))continue
        seen.add(i)
        if(!declarations.has(token))declarations.set(token,'h'+declarations.size)
        expressions.push(declarations.get(token)+'.'+branch+'.e')
        requests.push({operation:'hit',input,skill:{...skill,index},branch})
      }
    }
    if(!requests.length){issue({reason:'no available branch'});continue}
    const source=[...[...declarations].map(([key,name])=>'dmg '+name+' = '+role+'.'+key+args),
      'print('+expressions.join(',')+')','result = '+expressions.join(' + ')].join('\n')
    const [panel,base,other,gained,search,gain,...hits]=nativeBatch(exe,[
      {operation:'panel',input},
      ...[input,swap,plus].map(input=>({operation:'dsl',input,source})),
      {operation:'search',input,source,inventory,limit:2,verify:true},
      {operation:'gain',input,source,stat:'ATKPercentage',step:0.058,count:1},
      ...requests])
    const failed=[panel,base,other,gained,search,gain,...hits].find(r=>r.error)
    if(failed){issue(failed.error);continue}
    let total=0
    for(const [i,hit] of hits.entries()){
      const direct=hit[requests[i].branch].expectation
      total+=direct
      if(!near(base.output[i],direct))issue({index:requests[i].skill.index,term:expressions[i],dsl:base.output[i],direct})
      for(const [k,v] of Object.entries(panel))if(typeof v==='number'&&!near(hit.panel[k],v))issue({panel:k,v,actual:hit.panel[k]})
    }
    if(!near(total,base.result))issue({total,base:base.result})
    const ranks=search.rows.map(r=>r.ids[2])
    if(!search.complete||ranks.length!==2||new Set(ranks).size!==2||
      search.rows.some(r=>!near(r.value,({3:total,6:other.result})[r.ids[2]]))||
      search.rows[0].value<search.rows[1].value)issue({ranks,total,other:other.result})
    if(!near(gain.base,total)||!near(gain.points[0].value,gained.result))issue({gain,gained:gained.result})
    summary.profiles++
    summary.branches+=hits.length
    summary.ranks+=ranks.length
    summary.gains++
  }
  summary.indices+=seen.size
  const missing=Object.keys(data.skillNames[role]).filter(i=>!seen.has(i))
  if(missing.length)errors.push({role,missing})
}
writeFileSync(new URL('endpoints.json',root),JSON.stringify({summary,errors}))
console.log(JSON.stringify({...summary,issues:errors.length}))
if(errors.length){console.error(errors.slice(0,4));process.exitCode=1}
