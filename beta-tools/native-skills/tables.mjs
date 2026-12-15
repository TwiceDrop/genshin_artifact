// Offline data extraction. Only the published stat coefficients, talent rows,
// skill identities, editor fields and element/category are retained. No final
// damage, calculated panels, generated expressions, or character procedures.
import {writeFileSync,readFileSync,existsSync} from 'node:fs'
import {api,data} from '../runtime.mjs'
import {fixture,chars} from '../interface-audit-7108.mjs'

const handcrafted = new Set(["Ifa","YumemizukiMizuki","Lauma","Sandrone","Odette","AetherCryo","LumineCryo","YaeMiko","Qiqi","Mitya","Vesna","Anastasya","Danica","Alyosha","Valeriy"])
const out = new URL('../../native-kernel/src/skills/tables.json',import.meta.url)
const update = new Set(process.argv.slice(2))
const catalog = update.size && existsSync(out) ? JSON.parse(readFileSync(out)) : {}
const keys = ['atk_ratio','hp_ratio','def_ratio','em_ratio','extra_damage',
  'direct_stellarconduct_ratio','direct_moonelectro_ratio','direct_moonbloom_ratio','direct_mooncrystallize_ratio']
const inputs = {
  Nicole:{magus_arcane_active:false,c4_atk_buff_ratio:0},
  Varka:{p2_config:0},
  Illuga:{q_buff_active:false,p2_buff_active:false},
  Linnea:{talent1_enabled:false,talent2_mode:0,talent3_enabled:false},
  Zibai:{interval_mode:false,talent1_enabled:false,other_geo:0,hydro:0,kick2_rate:0,c1_rate:0,c2_talent2_rate:0,c4_rate:0,c6_light_excess:0},
  Columbina:{p1_max_hp_stack:false,p3_active:false,lunar_domain_active:false},
}
const options = {Mavuika:{after_q:false},Furina:{hp_above50_count:0},HuTao:{after_e:false},Skirk:{cunning_stacks:50},
  Yoimiya:{after_e:false}, Wanderer:{e_enabled:false}, Wriothesley:{under_chilling_penalty:false},
  Neuvillette:{talent1_stack:0},RaidenShogun:{resolve_stack:0}}
// Explicit NoConfig and opening the editor with its suggested options are
// distinct inputs. These values are verified with the legacy bare declaration.
const implicit = {
  Alhaitham:{under_e:false},Aloy:{coil_count:0},AratakiItto:{after_q:false},Candace:{crown:false},
  Cyno:{under_judication:false},Diluc:{pyro:false},Faruzan:{talent2_ratio:0},
  Freminet:{talent2_rate:0},Furina:{hp_above50_count:0},HuTao:{after_e:false},
  KamisatoAyaka:{after_dash:false},KamisatoAyato:{e_stack:0,in_q:false},Keqing:{after_e:false},
  Nahida:{q_bonus:false},Neuvillette:{talent1_stack:0},Noelle:{after_q:false},
  RaidenShogun:{under_e:false,resolve_stack:0},SangonomiyaKokomi:{after_q:false},
  Wanderer:{e_enabled:false},Xiao:{after_q:false},Yanfei:{after_q:false},Yoimiya:{after_e:false},
}
const tags = ['BonusNormalAttack','BonusChargedAttack','BonusPlungingAttack','BonusElementalSkill','BonusElementalBurst']
const markers = {name:'ExtensionEffect',config:{ExtensionEffect:{label:'native_trait',values:Object.fromEntries(tags.map((k,i)=>[k,2**i/100]))}}}
const types = ['BonusOther',...tags]
const round = value => Number(value.toPrecision(12))
function attributes(hit) {
  return keys.map(k => {
    if (k==='extra_damage'&&!hit.is_heal&&!hit.is_shield) return 0
    return round(Object.values(hit[k]??{}).reduce((x,y)=>x+y,0))
  })
}
const fields = list => (list??[]).map(({name,type,default:value,min,max,options})=>
  ({name,type,value,min:min??(options?0:undefined),max:max??(options?options.length-1:undefined)}))
let count=0, missing=0
for (const role of Object.keys(chars).sort()) {
  if (handcrafted.has(role) || (update.size && !update.has(role))) continue
  const x=fixture(role)
  x.artifacts=[]
  x.character.level=1
  if (inputs[role]) Object.assign(x.character.params[role],inputs[role])
  if (options[role]) Object.assign(x.skill.config[role],options[role])
  const talent = (a,b=a,c=a) => {
    // The release bridge has already corrected Jahoda's normal attack.
    // Her E and Q still subtract one internally, including at rank one.
    const offset = role==='Jahoda' ? 1 : 0
    Object.assign(x.character,{skill1:a,skill2:b+offset,skill3:c+offset})
    return api.CalculatorInterface.get_damage_analysis(x,null)
  }
  const rows=[]
  for(const [index,name] of Object.entries(data.skillNames[role])) {
    x.skill.index=Number(index)
    x.buffs=[]
    try {
      const baseline=talent(0)
      const {element,is_heal:heal,is_shield:shield}=baseline
      const coeff=[attributes(baseline)]
      for (let i=1;i<15;i++) coeff.push(attributes(talent(i)))
      const changed=[talent(1,0,0),talent(0,1,0),talent(0,0,1)].map(attributes)
      x.buffs=[markers]
      const bonus=talent(0).bonus?.native_trait
      const category=bonus===undefined ? types[0] : tags[Math.log2(Math.round(bonus*100))]
      if (!category) throw Error('multiple categories '+bonus)
      const terms={}
      for (const [i,key] of keys.entries()) {
        const series=coeff.map(v=>v[i])
        if(series.every(x=>x===0))continue
        if (!series.every(Number.isFinite)) throw Error('nonfinite '+key)
        if (series.every(v=>v===series[0])) {terms[key]=series[0];continue}
        const which=changed.map((v,j)=>v[i]!==series[0]?j+1:0).filter(Boolean)
        if (role==='Razor' && which.length===2 && name.startsWith('QNormal')) {
          const normal=rows[Number(index)-12].atk_ratio
          terms[key]={talent:3,values:series.map((v,j)=>round(v/normal.values[j]))}
          continue
        }
        if (role==='Wriothesley' && which.length===2 && key==='direct_stellarconduct_ratio') {
          terms[key]={talent:1,values:series.map((v,j)=>round(v/rows[0].infused.values[j]))}
          terms.infused=rows[0].infused
          continue
        }
        if (role==='ShikanoinHeizou' && which.length===2 && name==='Normal4') {
          // Read the three individual entries in Rust, including the release
          // kernel's distinct talent selector on the last hit.
          continue
        }
        if(which.length!==1)throw Error('mixed talent '+key+' '+which)
        terms[key]={talent:which[0],values:series}
      }
      const direct=Object.keys(baseline).filter(k=>k.startsWith('direct_')&&baseline[k]?.expectation!==undefined)
      if (role==='Jahoda'&&heal) {
        // The legacy healing breakdown combines the ATK term with the
        // constant. A second ATK point isolates the two talent coefficients.
        const base=Object.values(baseline.atk).reduce((a,b)=>a+b,0)
        const combined=terms.extra_damage.values
        x.buffs=[{name:'ATKFixed',config:{ATKFixed:{value:1000}}}]
        const scaling=combined.map((amount,i)=>round((attributes(talent(i))[4]-amount)/1000))
        terms.atk_ratio={talent:3,values:scaling}
        terms.extra_damage={talent:3,values:combined.map((v,i)=>round(v-base*scaling[i]))}
      }
      const toggle = {Yoimiya:'after_e',Wanderer:'e_enabled',Wriothesley:'under_chilling_penalty'}[role]
      if (toggle && (terms.atk_ratio || terms.direct_stellarconduct_ratio)) {
        const field=terms.atk_ratio?'atk_ratio':'direct_stellarconduct_ratio'
        const j=keys.indexOf(field)
        x.skill.config[role][toggle]=true
        const series=coeff.map((v,i)=>round(attributes(talent(i))[j]/v[j]))
        if(series.some(v=>v!==1))terms.infused={talent:2,values:series}
        x.skill.config[role][toggle]=false
      }
      rows.push({index:Number(index),name,element,category,kind:heal?'heal':shield?'shield':'damage',...terms,...(direct.length?{direct}:{})})
      count++
    } catch(e) {
      missing++
      console.warn(role,index,name,String(e.message??e).slice(0,90))
    }
  }
  const settings=fields(chars[role].configSkill)
  const bare=role.startsWith('Manekina')?{e_infusion:false}:implicit[role]
  for(const field of settings)if(Object.hasOwn(bare??{},field.name))field.implicit=bare[field.name]
  catalog[role]={element:chars[role].element,params:fields(chars[role].config),options:settings,rows}
}
const lines=Object.keys(catalog).sort().map(k=>JSON.stringify(k)+':'+JSON.stringify(catalog[k]))
writeFileSync(out,'{\n'+lines.join(',\n')+'\n}\n')
console.log(JSON.stringify({roles:lines.length,count,missing}))
