// Focused cross-check of the player-visible branch catalog. All inputs are
// synthetic. Run after building the CLI, passing its path as the argument.
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {api, data} from '../runtime.mjs'
import {fixture} from '../interface-audit-7108.mjs'
import {visibleDamageReactionKeys} from '../../src/algorithms/reaction-labels.mjs'

const executable = process.argv[2]
if (!executable) throw Error('Expected a path to the mona-native executable')
const roles = [
    'Ifa','YumemizukiMizuki','Lauma','Sandrone','Odette',
    'AetherCryo','LumineCryo','Qiqi','YaeMiko','Mitya',
]
const phases = {
    Mitya:[['overload',{}],['steady',{core_mode:1}]],
    AetherCryo:[['conduct',{}],['swirl',{radiance_mode:2}],['ordinary',{radiance_mode:0}]],
    LumineCryo:[['conduct',{}],['swirl',{radiance_mode:2}],['ordinary',{radiance_mode:0}]],
}
const components = ['expectation','non_critical','critical']
const near = (x,y) => Number.isFinite(x)&&Number.isFinite(y)&&Math.abs(x-y)<1e-8*Math.max(1,Math.abs(y))

function calculate(request) {
    const child=spawnSync(executable,[],{input:JSON.stringify(request),encoding:'utf8',windowsHide:true})
    if(child.error)throw child.error
    if(child.status!==0)throw Error(child.stderr)
    return JSON.parse(child.stdout)
}

const issues=[]
for (const role of roles) {
    const covered=new Set()
    let matched=0, intentional=0
    for (const [phase,options] of phases[role]??[['default',{}]]) {
        const {character,weapon,artifact_config,artifacts,enemy,buffs,skill}=fixture(role)
        character.constellation=6
        Object.assign(character.params[role],options)
        const input={character,weapon,artifact_config,artifacts,enemy,buffs}
        for (const [index,token] of Object.entries(data.skillNames[role])) {
            skill.index=Number(index)
            const legacy=api.CalculatorInterface.get_damage_analysis({...input,skill},null)
            for(const branch of visibleDamageReactionKeys(legacy)){
                const old=legacy[branch]
                if(!old.expectation)continue
                const path=[role,phase,token,index,branch].join('/')
                const request={operation:'hit',input,skill,branch}
                // The old preview can show an Aggravate addend even when
                // the selected core cannot fire the underlying attack.
                if(role==='Mitya'&&branch==='aggravate'&&
                        (phase==='overload'&&index==='11'||phase==='steady'&&index==='7')){
                    assert.throws(()=>calculate(request),/inactive with this core/)
                    intentional++
                    continue
                }
                const current=calculate(request)
                assert.equal(current.skill,token,path)
                covered.add(index)
                const hit=current[branch]
                if(role==='Lauma'&&branch==='direct_moonbloom'){
                    // Confirmed C2/C6 split and Q10 prayer table supersede the
                    // legacy result. Independent numbers are in tests/branches.rs.
                    assert.ok(Number.isFinite(hit.expectation)&&hit.expectation>old.expectation,path)
                    intentional++
                    continue
                }
                const component=components.find(key=>!near(hit[key],old[key]))
                if(component)issues.push({path,component,legacy:old[component],rust:hit[component]})
                else matched++
            }
        }
    }
    const missing=Object.keys(data.skillNames[role]).filter(key=>!covered.has(key))
    if(missing.length)issues.push({role,missing})
    console.log(role,{indices:covered.size,matched,intentional})
}
if(issues.length) {
    console.error('Branch discrepancies',issues.length,issues.slice(0,10))
    process.exitCode=1
}
