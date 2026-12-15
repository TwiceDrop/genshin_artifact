// Compare buffs that do not use the declarative shared registry at the
// combined public panel and damage interfaces, including inactive controls.
import {api} from '../runtime.mjs'
import {buffs,fixture,namedBuff} from '../interface-audit-7108.mjs'
import {EXTENSION_BUFF_REGISTRY} from '../../beta-data/extension-buffs.mjs'
import {PREVIEW_BUFFS} from '../../beta-data/preview-7201-buffs.mjs'
import {nativeBatch} from '../native-stream.mjs'
import {mkdirSync,writeFileSync} from 'node:fs'
const [exe,...filter]=process.argv.slice(2)
if (!exe) throw Error('Expected path to mona-native')
const manual=Object.keys(buffs).filter(k=>!EXTENSION_BUFF_REGISTRY.has(k.replace(/^LumineCryo/,'AetherCryo'))&&!PREVIEW_BUFFS[k])
const root=new URL('../../.cache/test/native-skills/',import.meta.url)
mkdirSync(root,{recursive:true})
const sum=obj=>Object.values(obj??{}).reduce((a,b)=>a+b,0)
const near=(x,y)=>Number.isFinite(x)&&Number.isFinite(y)&&Math.abs(x-y)<1e-8*Math.max(1,Math.abs(y))
const samples=[
  ['Kaeya',0],['Kaeya',10],['Xiangling',12],['Fischl',10],['Mona',10],['Alhaitham',12],
  ['Zibai',14],['Xianyun',16],['YaeMiko',14,'direct_stellarconduct'],['Vesna',13,'direct_stellarswirl'],
]
const out={},checks=[]
let panels=0,hits=0,adjusted=0
for(const name of manual){
  if(filter.length&&!filter.includes(name))continue
  for(const mode of ['active','partial','locked']){
    const buff=namedBuff(name)
    const args=buff.config[name]
    if(args)for(const key in args){
      if(key==='value')args[key]=173
      if(key==='p')args[key]=15
      if(key==='refine')args[key]=mode==='partial'?3:5
      if(key==='constellation')args[key]=6
      if(['rate','rate1','rate2','ratio','coverage'].includes(key))args[key]=mode==='partial'?0.5:1
      if(key==='ordinary_mode')args[key]=mode!=='partial'
    }
    if(mode==='locked')buff.lock=true
    for(const [role,index,branch='normal'] of samples){
      const {character,weapon,artifacts,artifact_config,enemy,skill}=fixture(role)
      skill.index=index
      const input={character,weapon,artifacts,artifact_config,enemy,buffs:[buff]}
      const key=mode+'/'+role+'/'+index
      function issue(error){(out[name]??={})[key]=error}
      try{
        let reference=input
        // The old Vesna adapter passes these three weapons to a different
        // kernel which always grants 100% coverage. Express the independent
        // R3 half-coverage amounts through the ordinary panel controls.
        if(role==='Vesna'&&mode==='partial'){
          const p={ThrillingTalesOfDragonSlayers:18,Moonpiercer:12,HakushinRing:7.5}[name]
          if(p){
            const effect=name==='HakushinRing'?'CustomElementalBonus':'ATKPercentage'
            const config=effect==='ATKPercentage'?{p}:{p,element:'Electro'}
            reference={...input,buffs:[{name:effect,config:{[effect]:config}}]}
            adjusted++
          }
        }
        const legacy=api.CalculatorInterface.get_damage_analysis({...reference,skill},null)
        const attributes=api.CommonInterface.get_attribute(reference)
        // The Vesna facade forwards elevation only. The shared C6 rule
        // includes both elemental bonuses, neither increases Anemo damage.
        if(role==='Vesna'&&name==='VodyanitsaC6'&&mode!=='locked'){
          attributes.bonus_hydro={VodyanitsaC6:0.6}
          attributes.bonus_cryo={VodyanitsaC6:0.6}
          adjusted++
        }
        const request={operation:'hit',input,skill,branch}
        checks.push({request,check(result) {
          if(result.error){issue(result.error);return}
          const old=legacy[branch],actual=result[branch],diff={}
          panels++
          for(const [k,v] of Object.entries(attributes)){
            if(!near(result.panel[k],sum(v)))diff[k]=[sum(v),result.panel[k],v]
          }
          hits++
          for(const k of ['non_critical','critical','expectation']){
            if(!near(old[k],actual[k]))diff[k]=[old[k],actual[k]]
          }
          if(Object.keys(diff).length)issue({...diff,raw:legacy.bonus,flat:legacy.extra_damage,detail:result.detail})
        }})
      }catch(e){issue(String(e.message??e))}
    }
  }
}
const values=nativeBatch(exe,checks.map(c=>c.request))
checks.forEach(({check},i)=>check(values[i]))
writeFileSync(new URL('buffs.json',root),JSON.stringify(out))
console.log(JSON.stringify({names:filter.length||manual.length,panels,hits,adjusted,issues:Object.keys(out).length}))
for(const [name,errs] of Object.entries(out))console.log(name,Object.keys(errs).length,Object.keys(errs)[0])
if(Object.keys(out).length)process.exitCode=1
