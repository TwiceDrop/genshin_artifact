import test from 'node:test'
import assert from 'node:assert/strict'
import {api} from '../beta-tools/runtime.mjs'
import {comparePiece, validateRemoval, aggregateReturns, monaObjective} from '../src/algorithms/artifact-depth.mjs'

const worn=['Flower','Feather','Sand','Goblet','Head'].map((slot,i)=>({
    id:i+1,set_name:i===4?'B':'A',slot,value:10,recharge:0.2,
}))
const piece={...worn[1],id:6,set_name:'B',value:20,recharge:0}
const backup={...worn[4],id:7,set_name:'A',value:9}
const measure=gear=>({value:gear.reduce((n,a)=>n+a.value,0),panel:{recharge:1+gear.reduce((n,a)=>n+a.recharge,0)}})
const ctx={items:[...worn,piece,backup],worn,measure,mode:{Set4:'A'},bounds:{}}
test('仅替换会破坏四件套，重新配装能恢复；面板不足的高伤方案不算提升',()=>{
    const result=comparePiece(ctx,piece)
    assert.equal(result.swap.after.valid,false)
    assert.equal(result.swap.gain,null)
    assert.equal(result.search.after.value,59)
    assert.equal(result.search.gain,9)
    assert.ok(Math.abs(result.search.percent-.18)<1e-9)
    const limited=comparePiece({...ctx,bounds:{recharge:{min:1.9}}},piece)
    assert.equal(limited.search.after.valid,false)
    assert.equal(limited.search.gain,null)
    assert.equal(comparePiece({...ctx,worn:[]},piece).swap.status,'缺少穿戴记录')
})
test('整批损失时逐件加回，单件无损，零基线没有百分比',()=>{
    const duplicate={...worn[1],id:8}
    const low={...piece,value:1}
    const group={...ctx,mode:'Any',items:[...worn,duplicate,low]}
    assert.deepEqual(validateRemoval([group],[8],0).ids,[8])
    const r=validateRemoval([group],[2,8],0)
    assert.equal(r.ids.length,1)
    assert.equal(r.restored.length,1)
    assert.equal(r.initial[0].gain,-9)
    assert.equal(r.final[0].gain,0)
    assert.equal(comparePiece({...group,measure:()=>({value:0,panel:{}})},low).swap.percent,null)
})
test('满级可行、持平、提升与可保留原配装时的收益分别统计',()=>{
    const a=aggregateReturns([10,0,-3,null].map(gain=>({probability:.25,valid:gain!=null,gain,percent:gain/100})),.1)
    assert.deepEqual([a.feasible,a.positive,a.equal,a.target,a.mean,a.expected],[.75,.25,.25,.25,10,2.5])
})
test('预设普通技能与发布内核相同，指定面板可独立核对',()=>{
    const input={character:{name:'Kaeya',level:90,ascend:false,constellation:0,skill1:9,skill2:9,skill3:9,params:'NoConfig'},
        weapon:{name:'DullBlade',level:90,ascend:false,refine:1,params:'NoConfig'},enemy:null,buffs:[],artifact_config:null,
        skill:{index:0,config:'NoConfig'}}
    const artifacts=worn.map(({slot,id},i)=>({id,slot,star:5,level:20,set_name:'GladiatorsFinale',
        main_stat:i===0?['HPFixed',4780]:i===1?['ATKFixed',311]:['ATKPercentage',.466],sub_stats:[['Recharge',.2]]}))
    const value=api.CalculatorInterface.get_damage_analysis({...input,artifacts},null).normal.expectation
    assert.equal(monaObjective(api,input,'normal','None')(artifacts).value,value)
    assert.ok(monaObjective(api,input,'recharge','None')(artifacts).value>=2)
})
