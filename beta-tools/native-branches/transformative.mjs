// Synthetic public-output checks for the thirteen ordinary reactions. The
// older composition has two sets of coefficients. Rebase only affected rows
// using the developer-confirmed ratios, retaining the legacy bonus and EM.
import assert from 'node:assert/strict'
import {api} from '../runtime.mjs'
import {chars,fixture} from '../interface-audit-7108.mjs'
import {nativeBatch} from '../native-stream.mjs'

const [exe,...selection]=process.argv.slice(2)
if (!exe) throw Error('Expected a path to mona-native')
const roles=selection.length?selection:Object.keys(chars)
const extension=new Set(['Vesna','Vodyanitsa','Mitya','Valeriy','Anastasya','Danica'])
const changed={overload:[2,2.75],electro_charged:[1.2,2],shatter:[1.5,3],superconduct:[0.5,1.5]}
const fields=[
    'swirl_cryo','swirl_hydro','swirl_pyro','swirl_electro','overload','electro_charged',
    'shatter','superconduct','bloom','hyperbloom','burgeon','burning','crystallize',
]
const sum=map=>Object.values(map).reduce((n,v)=>n+v,0)
const near=(x,y)=>Number.isFinite(x)&&Number.isFinite(y)&&Math.abs(x-y)<=1e-8*Math.max(1,Math.abs(y))
const rows=[]
const phases=['base','gear','constellation']
for(const role of roles)for(const phase of phases){
    const {character,weapon,artifact_config,enemy,buffs,artifacts,skill}=fixture(role)
    if(phase==='base')artifacts.length=0
    if(phase==='constellation')character.constellation=6
    const input={character,weapon,artifact_config,enemy,buffs,artifacts}
    const reference=structuredClone(input)
    if(role==='Flins'&&character.constellation>=4){
        const atk=api.CommonInterface.get_attribute(reference).atk
        assert.equal(atk['荒山嘶啭之夜'],0.2)
        const delta=(atk['角色基础攻击']+atk['武器基础攻击'])*0.2-0.2
        reference.buffs.push({name:'ATKFixed',config:{ATKFixed:{value:delta}}})
    }
    if(role==='Lauma')reference.character.params.Lauma.pale_hymn_active=false
    // The legacy decoder still requires the unused skill slot.
    const old=api.CalculatorInterface.get_transformative_damage({...reference,skill})
    assert.deepEqual(Object.keys(old).sort(),[...fields].sort(),role)
    const expected={...old}
    if(!extension.has(role)){
        for(const [key,[before,after]] of Object.entries(changed))expected[key]*=after/before
        const em=sum(api.CommonInterface.get_attribute(reference).elemental_mastery)
        assert.equal(character.level,90)
        const shard=coefficient=>1851.060302734375*(1+coefficient*em/(1400+em))
        assert.ok(near(old.crystallize,shard(4.44)),role+' '+phase+' shard')
        expected.crystallize=shard(40/9)
    }
    if(role==='Lauma'){
        // The bare fixture uses Q10, Full Moon and skill level 10. The
        // confirmed ordinary seed prayer is 5 EM, plus 5 EM at C2.
        const em=sum(api.CommonInterface.get_attribute(reference).elemental_mastery)
        assert.equal(character.skill3,9)
        assert.equal(character.params.Lauma.talent2_mode,2)
        assert.ok(character.params.Lauma.pale_hymn_active&&character.params.Lauma.skill_res_minus_active)
        for(const key of ['bloom','hyperbloom','burgeon']){
            expected[key]+=em*(character.constellation>=2?10:5)*1.075
        }
    }
    rows.push({role,phase,old,expected,request:{operation:'transformative',input}})
}

const results=nativeBatch(exe,rows.map(row=>row.request))
const problems=[]
let unchanged=0,corrected=0
for(const [i,{role,phase,old,expected}] of rows.entries()){
    const result=results[i]
    if(result.error){problems.push({role,phase,error:result.error});continue}
    assert.deepEqual(Object.keys(result).sort(),[...fields].sort(),role)
    for(const key of fields){
        if(!near(result[key],expected[key])){
            problems.push({role,phase,key,expected:expected[key],actual:result[key],factor:result[key]/expected[key]})
        }else if(!near(expected[key],old[key])||role==='Flins'&&phase==='constellation')corrected++
        else unchanged++
    }
}
console.log({roles:roles.length,panels:rows.length,unchanged,corrected,problems:problems.length})
if(problems.length){
    for(const key of new Set(problems.map(row=>row.key))){
        const group=problems.filter(row=>row.key===key)
        console.error(key,group.length,[...new Set(group.map(row=>row.role))].slice(0,12),group[0])
    }
    process.exitCode=1
}
