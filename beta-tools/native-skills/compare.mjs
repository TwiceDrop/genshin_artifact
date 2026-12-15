// Compare every available branch by element, not just the default result.
// Uses the published path only as an independent offline oracle.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs'
import {api,data} from '../runtime.mjs'
import {fixture,chars} from '../interface-audit-7108.mjs'
import {nativeBatch} from '../native-stream.mjs'
import {visibleDamageReactionKeys} from '../../src/algorithms/reaction-labels.mjs'

const [exe,...filter]=process.argv.slice(2)
if(!exe) throw Error('Pass the path to mona-native')
const books=JSON.parse(readFileSync(new URL('../../native-kernel/src/skills/tables.json',import.meta.url)))
const roles=Object.keys(books).filter(k=>!filter.length||filter.includes(k)||filter.includes(chars[k].element))
const phases=process.env.MONA_PHASES?.split(',')??['base','gear','constellation']
const sum=obj=>Object.values(obj??{}).reduce((a,b)=>a+b,0)
const near=(a,b)=>Number.isFinite(a)&&Number.isFinite(b)&&Math.abs(a-b)<=1e-8*Math.max(1,Math.abs(b))
const details={}
const root=new URL('../../.cache/test/native-skills/',import.meta.url)
mkdirSync(root,{recursive:true})
const count={panels:0,results:0,matches:0,independent:0,corrections:{}}
function corrected(name) {
  count.independent++
  count.corrections[name]=(count.corrections[name]??0)+1
}
function options(x,phase){
  const who=x.character.name
  if (phase==='implicit')x.skill.config='NoConfig'
  if (phase==='base') x.artifacts=[]
  if (phase==='gear'){
    Object.assign(x.character,{skill1:5,skill2:6,skill3:7})
    x.artifacts[2].main_stat=['ElementalMastery',187]
    x.artifacts[3].main_stat=['DEFPercentage',0.583]
    x.artifacts[4].main_stat=['CriticalRate',0.311]
  }
  if (phase==='constellation')x.character.constellation=6
  if (phase==='low'){
    x.artifacts=[]
    Object.assign(x.character,{level:20,skill1:0,skill2:0,skill3:0})
  }
  if (phase==='mid'){Object.assign(x.character,{level:50,skill1:2,skill2:3,skill3:4,constellation:2})}
  if (['max','min','buffed'].includes(phase)){
    Object.assign(x.character,{constellation:6,skill1:6,skill2:9,skill3:11})
    for (const [opt,fields] of [[x.character.params[who],books[who]?.params],[x.skill.config[who],books[who]?.options]]) {
      if (!fields) continue
      for (const f of fields) {
        if (f.type==='bool')opt[f.name]=(phase!=='min')
        else if (phase==='max') opt[f.name]=f.max??f.value
        else if (phase==='min') opt[f.name]=f.min??f.value
      }
    }
    if (phase==='buffed') {
      x.buffs=[{name:'BennettQ',config:{BennettQ:{base_atk:720,c1:true,skill3:9}}},
        {name:'NahidaTalent1',config:{NahidaTalent1:{max_em:836}}},
        {name:'IndependentDamageMultiplier',config:{IndependentDamageMultiplier:{p:165}}},
        {name:'XilonenE',config:{XilonenE:{elements:['Geo','Pyro','Hydro','Cryo'],skill_level:10}}}]
    }
  }
}
function record(role,phase,request,old,correction){
  const mode=details[role][phase]
  const label=request.operation==='panel'?'panel':request.skill.index+'.'+request.branch
  return result=>{
    if(result.error){mode.errors[label]=result.error;return}
    if(request.operation==='panel'){
      count.panels++
      for(const [k,v] of Object.entries(old)) if (!near(result[k],sum(v))) mode.panel[k]=[sum(v),result[k],v]
      return
    }
    count.results++
    const dmg=old[request.branch]
    const actual=result[request.branch]
    const values=['expectation','critical','non_critical']
    const matches=ratio=>values.every(k=>near(dmg[k]*ratio,actual[k]))&&result.element===old.element
    if(matches(1)){if(correction)corrected(correction);else count.matches++;return}
    if(role==='Diona'&&request.skill.index===10&&request.input.character.constellation>=2){
      // The 7.3.00 single path grants C2 twice. Retain the skill bonus
      // and remove the extra multiplier. The shield is a distinct branch.
      if(matches(1/1.15)){corrected('Diona.paws');return}
    }
    if(role==='Albedo'&&request.input.character.level!==90){
      // Legacy ATK scaling uses level 90 even at levels 20 and 50.
      const level=request.input.character.level
      const enemy=request.input.enemy?.level??90
      const def=(a,b)=>(a+100)/(a+b+200)
      if(matches(def(level,enemy)/def(90,enemy))){corrected('Albedo.level');return}
    }
    if(request.infusion&&request.branch.startsWith('direct_')&&old.element===request.infusion){
      const uninfused=api.CalculatorInterface.get_damage_analysis({...request.input,skill:request.skill},null)
      if(uninfused.element===result.element&&values.every(k=>near(dmg[k],actual[k])&&near(uninfused[request.branch][k],actual[k]))){
        corrected('direct.element');return
      }
    }
    if(role==='Aino' && ['vaporize','melt'].includes(request.branch)){
      // This legacy preview omits convertible EM, though the DSL uses it.
      // Check all three components against the independent amplification rule.
      const em=sum(old.em)
      const strong=request.branch==='vaporize'?old.element==='Hydro':old.element==='Pyro'
      const amp=(strong?2:1.5)*(1+25*em/(9*(1400+em)))
      if(values.every(k=>near(old.normal[k]*amp,actual[k])) && result.element===old.element){corrected('Aino.mastery');return}
    }
    const keep=['atk_ratio','hp_ratio','def_ratio','em_ratio','extra_damage','bonus','critical','critical_damage','def_minus','def_penetration','res_minus','healing_bonus','independent_multiplier','shield_strength','atk','hp','def','em']
    mode.hit[label]={
      skill:result.skill,expected:values.map(k=>dmg[k]),actual:values.map(k=>actual[k]),
      element:[old.element,result.element],
      old:Object.fromEntries(Object.entries(old).filter(([k,v])=>v&&typeof v==='object'&&Object.keys(v).length&&(keep.includes(k)||k.startsWith('direct_')||k.startsWith('elevate_')))),
      native:result.detail
    }
  }
}
for (const role of roles){
  details[role]={}
  const requests=[],checks=[]
  for(const phase of phases){
    const mode=details[role][phase]={panel:{},hit:{},errors:{}}
    const x=fixture(role)
    options(x,phase)
    const {character,weapon,buffs,enemy,artifact_config,artifacts}=x
    const input={character,weapon,buffs,enemy,artifact_config,artifacts}
    // Two old inputs cannot serve as a numerical oracle. Use the separately
    // verified neutral state and independently supply the approved change.
    const reference=structuredClone(input)
    let correction
    if(['AetherElectro','LumineElectro'].includes(role)&&character.params[role].amulet_active&&character.level>60){
      reference.character.params[role].amulet_active=false
      const before=sum(api.CommonInterface.get_attribute(reference).recharge)
      reference.buffs.push({name:'Recharge',config:{Recharge:{p:20+10*before}}})
      correction='Traveler.amulet'
    }
    if(role==='Neuvillette'&&character.params[role].current_hp<30){
      reference.character.params[role].current_hp=30
      correction='Neuvillette.hp'
    }
    if(role==='Flins'&&character.constellation>=4){
      const a=api.CommonInterface.get_attribute(reference).atk
      if(a['荒山嘶啭之夜']!==0.2)throw Error('Check the legacy Flins C4 reference')
      const base=a['角色基础攻击']+a['武器基础攻击']
      reference.buffs.push({name:'ATKFixed',config:{ATKFixed:{value:0.2*base-0.2}}})
      correction='Flins.attack'
    }
    function submit(q,old){requests.push(q);checks.push(record(role,phase,q,old,correction))}
    try{submit({operation:'panel',input},api.CommonInterface.get_attribute(reference))}
    catch(e){mode.errors.panel=String(e.message??e);continue}
    for(const [index] of Object.entries(data.skillNames[role])){
      const skill={...x.skill,index:Number(index)}
      const legacy=structuredClone(reference)
      if(role==='Jahoda'){legacy.character.skill2++;legacy.character.skill3++}
      try {
        const infusion=phase==='infused'?'Pyro':null
        const sample={...legacy,skill}
        if(role==='Vodyanitsa'&&phase==='implicit'&&skill.index===11){
          // The legacy bridge sends an incomplete config on this one path.
          sample.skill={...skill,config:fixture(role).skill.config}
        }
        const old=api.CalculatorInterface.get_damage_analysis(sample,infusion)
        for(const branch of visibleDamageReactionKeys(old)){
          if(!old[branch]||!Number.isFinite(old[branch].expectation))continue
          submit({operation:'hit',input,skill,branch,infusion},old)
        }
      } catch(e){mode.errors[index]=String(e.message??e)}
    }
  }
  const results=nativeBatch(exe,requests)
  checks.forEach((check,i)=>check(results[i]))
}
const failed=[]
for(const [role,r] of Object.entries(details)){
  const phases=Object.entries(r).map(([phase,m])=>{
    const n=Object.keys(m.hit).length,p=Object.keys(m.panel),e=Object.keys(m.errors).length
    return n||p.length||e?phase+' '+[...p,n,e?'errors='+e:''].filter(Boolean).join(','):''
  }).filter(Boolean)
  if(phases.length)failed.push([role,...phases])
}
const report=process.env.MONA_REPORT ?? 'results'
if (!/^[a-z0-9_-]+$/.test(report)) throw Error('Expected a local report name')
writeFileSync(new URL(report+'.json',root),JSON.stringify(details))
console.log(JSON.stringify({roles:roles.length,passed:roles.length-failed.length,...count}))
for(const line of failed)console.log(line.join(' '))
if(failed.length)process.exitCode=1
