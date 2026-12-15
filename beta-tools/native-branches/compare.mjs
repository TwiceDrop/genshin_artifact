// Focused cross-check of the player-visible branch catalog. All inputs are
// synthetic. Run after building the CLI, passing its path as the argument.
import assert from 'node:assert/strict'
import {nativeBatch} from '../native-stream.mjs'
import {api, data} from '../runtime.mjs'
import {fixture} from '../interface-audit-7108.mjs'
import {visibleDamageReactionKeys} from '../../src/algorithms/reaction-labels.mjs'

const executable = process.argv[2]
if (!executable) throw Error('Expected a path to the mona-native executable')
const roles = [
    'Ifa','YumemizukiMizuki','Lauma','Sandrone','Odette',
    'AetherCryo','LumineCryo','Qiqi','YaeMiko','Mitya',
    'Alyosha','Vesna','Valeriy','Anastasya','Danica',
]
const phases = {
    Qiqi:[['inactive',{stellar_conduct_state:false}],['radiance',{}]],
    Mitya:[['overload',{}],['steady',{core_mode:1}]],
    AetherCryo:[['conduct',{}],['swirl',{radiance_mode:2}],['ordinary',{radiance_mode:0}]],
    LumineCryo:[['conduct',{}],['swirl',{radiance_mode:2}],['ordinary',{radiance_mode:0}]],
    Vesna:[['swirl',{}],['ordinary',{radiance:false,stance:false,disciplinary_stacks:4}]],
    Valeriy:[['radiance',{}],['directive',{radiance:false,directive:true,momentum:100,shield_overflow:5,c2_active:true,c6_active:true}]],
    Anastasya:[['idle',{}],...[1,2].flatMap(protection=>[0,1,2].map(radiance=>[
        'protection'+protection+'rad'+radiance,{protection,radiance,honors:3.5,burst_active:true}
    ]))],
    Danica:[['idle',{}],...[1,2].flatMap(form=>[true,false].map(radiance=>[
        'form'+form+'rad'+radiance,{form,radiance,burst_active:true,ode:4,cleaning_stacks:3,order:true}
    ]))],
}
const components = ['expectation','non_critical','critical']
const near = (x,y) => Number.isFinite(x)&&Number.isFinite(y)&&Math.abs(x-y)<1e-8*Math.max(1,Math.abs(y))

const issues=[]
const selection=process.argv.slice(3)
for(const name of selection)assert.ok(roles.includes(name),name)
for (const role of selection.length ? selection : roles) {
    const covered=new Set(), rows=[]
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
                const request={operation:'hit',input,skill:{...skill},branch}
                // The old preview can show an Aggravate addend even when
                // the selected core or form cannot fire the underlying attack.
                const inactive=branch==='aggravate'&&(
                    (role==='Mitya'&&(phase==='overload'&&index==='11'||phase==='steady'&&index==='7'))||
                    (role==='Danica'&&!legacy.normal?.expectation&&!legacy.stellar_detail)
                )
                rows.push({request,path,old,token,index,branch,inactive,phase})
            }
        }
    }
    const results=nativeBatch(executable,rows.map(r=>r.request))
    for(const [i,{path,old,token,index,branch,inactive,phase}] of rows.entries()){
        const current=results[i]
        if(inactive){
            assert.equal(current.error?.stage,'input',path)
            assert.match(current.error.reason,/inactive with this (core|form)|unsupported value Danica\[\d+\]/,path)
            intentional++
            continue
        }
        assert.equal(current.skill,token,path+JSON.stringify(current.error??''))
        covered.add(index)
        const hit=current[branch]
        if(role==='Qiqi'&&phase==='radiance'){
            // Dull Blade and Qiqi give 185 + 287 base ATK. C2 adds 236
            // instead of the old 0.5. Fixed healing never scales with ATK.
            const without=185+287+84.96+970.856
            assert.ok(near(current.panel.atk,without+236),path)
            const fixed=({13:148,14:991,18:1270}[index]??0)*1.222
            for(const field of components){
                const expected=(old[field]-fixed)*(without+236)/(without+0.5)+fixed
                assert.ok(near(hit[field],expected),path+'/'+field)
            }
            intentional++
            continue
        }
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
    const missing=Object.keys(data.skillNames[role]).filter(key=>!covered.has(key))
    if(missing.length)issues.push({role,missing})
    console.log(role,{indices:covered.size,matched,intentional})
}
if(issues.length) {
    console.error('Branch discrepancies',issues.length,issues.slice(0,10))
    process.exitCode=1
}
