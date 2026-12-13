import test from 'node:test'
import assert from 'node:assert/strict'
import {cost, allocate, topForecast, action} from '../src/algorithms/artifact-planning.mjs'
import {buildProfiles} from '../src/algorithms/artifact-match-profiles.mjs'
test('经验和摩拉只算剩余部分，满级不入队',()=>{
    assert.deepEqual(cost(6,850),{level:8,next:15000,full:240750,spent:29725,estimated:false})
    assert.equal(cost(0).full,270475)
    assert.equal(cost(20).next,0)
    assert.equal(action(0,30,false,4),'暂停投入')
    assert.equal(action(.3,30,false,4),'继续至下一节点')
    assert.equal(action(.3,30,false,20),'继续至满级')
    assert.equal(action(1,30,true,20),'已达到目标')
})
test('分别保留经验与摩拉，跳过贵的并重排同一岗位',()=>{
    const a={id:1,role:'凯亚',position:'sand',level:6,probability:.5,expected:5,shortage:true}
    const b={...a,id:2,level:7},c={...b,id:3,role:'夜兰'}
    const cfg={xp:20000,mora:20000,saveXp:1000,saveMora:1000,priority:['凯亚'],mode:'save'}
    for(const key of ['xp','mora']) {
        const rows=allocate([a,b,c,{...a,id:4,level:20}],{...cfg,[key]:10000})
        assert.equal(rows.length,3)
        assert.deepEqual(rows.filter(r=>r.fits).map(r=>r.id),[2])
        assert.equal(rows.at(-1).used,8350)
    }
    assert.equal(allocate([a,b,c],{...cfg,priority:['夜兰']})[0].id,3)
    assert.equal(allocate([{...a,level:20,reached:true},b,c],cfg)[0].id,3)
})
test('第四条的各个档位按实际历史重算，分支概率可还原总概率',()=>{
    const item={id:1,position:'feather',level:3,star:5,setName:'emblemOfSeveredFate',
        mainTag:{name:'attackStatic',value:86},normalTags:[{name:'critical',value:.039},{name:'criticalDamage',value:.078},{name:'attackPercentage',value:.058}]}
    const profile=buildProfiles([{name:'雷电将军',elem:'electro'}])[0]
    const a=topForecast(item,profile,34)
    assert.ok(new Set(a.next.map(n=>n.name)).size>1)
    assert.ok(Math.abs(a.next.reduce((s,n)=>s+n.probability*n.target,0)-a.probability)<1e-8)
    assert.equal(topForecast(item,profile,100).probability,0)
    const upgraded={...item,level:4,mainTag:{name:'attackStatic',value:100},normalTags:[...item.normalTags,{name:'lifeStatic',value:299}]}
    assert.equal(topForecast(upgraded,profile,34).next.length,16)
})
