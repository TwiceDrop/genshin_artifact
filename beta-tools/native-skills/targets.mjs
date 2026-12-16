// Only public target metadata is extracted. Scoring rules live in Rust.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs'
import {api,data} from '../runtime.mjs'
import {fixture,targets,optimizer} from '../interface-audit-7108.mjs'
import {nativeBatch} from '../native-stream.mjs'
import {nativeTargetFunctionData} from '../../src/assets/target_function.js'
const [exe,...selection]=process.argv.slice(2)
const schemas=Object.fromEntries(Object.entries(nativeTargetFunctionData).map(([n,t])=>[n,{
  owner:t.for,fields:Object.fromEntries((t.config??[]).map(c=>[c.name,c.type==='option'?c.options.length:c.type]))
}]))
const table=new URL('../../kuutar_core/src/targets/catalog.json',import.meta.url)
const serialized=JSON.stringify(schemas,null,2)+'\n'
if(exe==='--write'){mkdirSync(new URL('.',table),{recursive:true});writeFileSync(table,serialized)}
else if(readFileSync(table,'utf8').replaceAll('\r\n','\n')!==serialized)throw Error('Target configuration metadata changed')
if(!exe||exe==='--write')process.exit()
const dir=new URL('../../.cache/test/native-skills/',import.meta.url)
mkdirSync(dir,{recursive:true})
const requests=[],records=[]
const cases=process.env.MONA_TARGET_PHASES?.split(',')??['default','swap','six','options']
for(const [name,t]of Object.entries(targets)){
  if(selection.length&&!selection.includes(t.for)&&!selection.includes(name))continue
  for(const phase of cases){
    const x=fixture(t.for==='common'?'Mona':t.for,name)
    if(phase==='options'){
      if(!t.config?.length)continue
      for(const field of t.config){
        const p=x.target_function.params[name]
        if(field.type==='bool')p[field.name]=!p[field.name]
        if(field.type==='option')p[field.name]=field.options.length-1
        if(field.type==='float')p[field.name]=Math.min(field.max??Infinity,Math.max(field.min??-Infinity,p[field.name]===0?0.36:p[field.name]*0.7))
        if(field.type==='int')p[field.name]=field.max??p[field.name]
      }
    }
    if(phase==='swap'){
      x.artifacts[2].main_stat=['ElementalMastery',187]
      x.artifacts[3].main_stat=['HPPercentage',0.466]
      x.artifacts[4].main_stat=['CriticalRate',0.311]
      x.character.skill1=6
      x.character.skill2=7
      x.character.skill3=8
    }
    if(phase==='six')x.character.constellation=6
    const {character,weapon,buffs,enemy,artifacts,artifact_config,target_function:goal}=x
    const input={character,weapon,buffs,enemy,artifacts,artifact_config}
    requests.push({operation:'score',goal,input})
    const row={name,phase}
    records.push(row)
    try{
      row.old=api.OptimizeSingleWasm.optimize(optimizer(x),artifacts)[0].value
      row.expected=expected(x,row.old)
    }catch(error){row.legacyError=String(error.message??error)}
  }
}
const rows=nativeBatch(exe,requests)
const failed={},mismatch={}
const near=(a,b)=>Number.isFinite(a)&&Number.isFinite(b)&&Math.abs(a-b)<=1e-8*Math.max(1,Math.abs(a))
let matches=0,independent=0,locked=0
for(let i=0;i<rows.length;i++){
  const result=rows[i],r=records[i]
  r.actual=result.value
  if(result.error){
    r.error=result.error
    if(r.legacyError&&r.phase==='options'&&
        (r.name==='SandroneStellarSwirl'&&r.legacyError.includes('六命')&&result.error.reason.includes('C6ClusterStellar')||
        r.name==='YumemizukiMizukiStellarSwirl'&&r.legacyError.includes('一命')&&result.error.reason.includes('C1StellarSwirl'))){
      locked++;continue
    }
    failed[r.name]??=result.error.reason;continue
  }
  if(near(r.old,r.actual)){matches++;continue}
  if(near(r.expected,r.actual)){independent++;continue}
  ;(mismatch[r.name]??={})[r.phase]=[r.old,r.actual]
}
writeFileSync(new URL('scores.json',dir),JSON.stringify({records,failed,mismatch}))
console.log(JSON.stringify({names:new Set(records.map(r=>r.name)).size,rows:records.length,matches,independent,locked,failed:Object.keys(failed).length,mismatch:Object.keys(mismatch).length}))
if(matches+independent+locked!==records.length)process.exitCode=1

// Independent expectations for the intentional changes in this synthetic
// matrix. No native score or panel participates in computing these values.
function expected(x,old) {
  const {character:c,target_function:goal}=x
  const n=goal.name,p=goal.params[n],role=c.name
  const hit=(key,branch)=>{
    const index=Object.values(data.skillNames[role]).indexOf(key)
    return api.CalculatorInterface.get_damage_analysis({...x,skill:{...x.skill,index}},null)[branch].expectation
  }
  if(n==='AlhaithamDefault'){
    const weighted=key=>hit(key,'normal')*(1-p.spread_ratio)+hit(key,'spread')*p.spread_ratio
    return 2*p.charged_ratio*weighted('Charged11')+p.e_ratio*weighted('E2')+p.q_ratio*weighted('Q1')
  }
  if(n==='WriothesleyStellarConductCombo'&&c.constellation<6){
    return old-hit('Normal5C6IceConeStellar','direct_stellarconduct')-hit('TianhuiVaultC6IceConeStellar','direct_stellarconduct')
  }
  if(!['QiqiDefault','FlinsDefault','YaeMikoDefault','CynoDefault','ChascaDefault','XianglingDefault','LaumaDefault'].includes(n))return old
  const panel=api.CommonInterface.get_attribute(x)
  const total=key=>Object.values(panel[key]??{}).reduce((a,b)=>a+b,0)
  if(n==='QiqiDefault'&&c.constellation>=2||n==='FlinsDefault'&&c.constellation>=4){
    const base=panel.atk['武器基础攻击']+panel.atk['角色基础攻击']
    const value=(base-1)*(n==='QiqiDefault'?0.5:0.2)
    const corrected={...optimizer(x),buffs:[{name:'ATKFixed',config:{ATKFixed:{value}}}]}
    return api.OptimizeSingleWasm.optimize(corrected,x.artifacts)[0].value
  }
  const em=total('elemental_mastery')
  if(n==='LaumaDefault'){
    const crit=1+(total('critical')+0.1)*(total('critical_damage')+0.2)
    const resistance=c.skill2===7?1.05:1.075
    const hold=c.skill2===7?2.432:2.736
    const body=hold*em*(1+Math.min(0.14,em*0.000175))*(1+6*em/(2000+em)+(c.constellation>=2?0.4:0))
    const prayer=em*((c.skill3===8?3.778:4)+(c.constellation>=2?4:0))
    return (body+prayer)*crit*resistance*(c.constellation>=6?1.25:1)
  }
  const trans=1446.8535*(1+16*em/(2000+em))*0.9
  if(n==='YaeMikoDefault')return old+48*p.hyperbloom_rate*(3*trans-1)*Math.min(total('recharge'),p.recharge_requirement)
  if(n==='ChascaDefault')return old+0.75*trans*p.electro_overload_rate
  if(n==='XianglingDefault')return old+0.75*trans*p.overload_rate*Math.min(total('recharge'),p.recharge_demand)
  if(n==='CynoDefault'){
    const rounds=p.until_expire?4:3
    const ec=2.5*(rounds+1)*p.elecharged_rate,ol=4*rounds*p.overload_rate,cores=5*rounds
    const before=ec&&ol&&p.hyperbloom_rate?1.2*ec+2*ol+3*cores:0
    const after=2*ec+2.75*ol+3*cores*p.hyperbloom_rate
    return old+(after-before)*trans*Math.min(total('recharge'),p.recharge_requirement)
  }
  return old
}
