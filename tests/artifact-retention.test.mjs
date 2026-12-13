import { Worker } from 'node:worker_threads'
import { createReviewClient } from '../src/algorithms/artifact-review-client.mjs'
import test from 'node:test'
import assert from 'node:assert/strict'
import { buildProfiles } from '../src/algorithms/artifact-match-profiles.mjs'
import { classify, reviewInventory, previewRemoval, changeMarks, undoMarks } from '../src/algorithms/artifact-retention.mjs'

const role = (name = '雷电将军', key = 'cpct') => ({
    ...buildProfiles([{ name, elem: name === '夜兰' ? 'hydro' : 'electro' }])[0],
    id: name + key, fixed: true, weights: { [key]: 100 }, target: 20,
})
const tag = (name,value) => ({ name, value })
const feather = (id, hits, setName='a') => ({
    id, level:20, star:5, setName, position:'feather', mainTag:tag('attackStatic',311),
    normalTags:[tag('critical',[.039,.078,.117,.156,.195,.233][hits]),tag('criticalDamage',.078),
        tag('attackPercentage',.058), tag('lifeStatic',[1793,1494,1195,896,598,299][hits])],
})
const seed = { ...feather(8,0), level:16, mainTag:tag('attackStatic',258),
    normalTags:[...feather(8,0).normalTags.slice(0,3),tag('lifeStatic',1494)] }
const request = (items, settings={}, profiles=[role()]) => ({ items, profiles, settings, owners:{},
    sets:{ a:'绝缘之旗印', b:'黄金剧团' }, id:items[0].id })

const policy = { clean:5, trial:20, exceptions:[], protectedIds:[] }
function full(items, settings={}, profiles=[role()]) {
    const r = request(items,{keep:1,...settings},profiles)
    delete r.id
    return {...r, policy, missing:[]}
}
test('已穿戴、锁定、指定的重要配装、缺项、试强化与清理边界',()=>{
    const item = seed
    const base = {id:item.id,probability:.2,rows:[{current:10,line:20,shortage:false,main:'首选',max:24}],scarcity:{rules:[]}}
    const decide = (p,context={}) => classify(item,{...base,probability:p},{...full([item]),...context}).mark
    assert.equal(decide(.2),'trial')
    assert.equal(decide(.05),'wait')
    assert.equal(decide(.049),'clean')
    assert.equal(decide(0,{missing:['x']}),'wait')
    assert.equal(decide(0,{owners:{8:'夜兰'}}),'core')
    assert.equal(decide(0,{policy:{...policy,protectedIds:[8]}}),'core')
    assert.equal(classify({...item,omit:true},base,full([item])).mark,'core')
})
test('同件随仓库成品改变，异常件不可清理，批量剔除后要留足空闲储备',()=>{
    const items=[feather(1,0),feather(2,0),feather(3,4)]
    const input = full(items,{rules:[{slot:'feather',tags:[],reserve:2}]})
    const report = reviewInventory(input)
    assert.deepEqual(report.records.map(r=>r.mark),['clean','clean','keep'])
    assert.equal(reviewInventory(full(items.slice(0,2))).records[0].mark,'keep')
    assert.equal(reviewInventory(full([{...seed,level:0}])).records[0].mark,'wait')
    const plan=previewRemoval(input,[1,2])
    assert.equal(plan.ids.length,1)
    assert.equal(plan.withdrawn.length,1)
    assert.equal(plan.remaining[0].available,2)
    assert.equal(previewRemoval(input,[3]).ids.length,0)
})
test('最后一件精通杯、跨批待清理、标记冲突与撤销',()=>{
    const cup={...feather(1,0),position:'cup',mainTag:tag('elementalMastery',187)}
    const input=full([cup],{rules:[{main:'elementalMastery',tags:[],reserve:1}]})
    assert.equal(reviewInventory(input).records[0].mark,'keep')
    const marks=changeMarks({manual:{1:'protect',2:'watch'}},[2],'pending')
    assert.equal(marks.manual[2],'pending')
    assert.deepEqual(undoMarks(marks).manual,{1:'protect',2:'watch'})
    const group=full([feather(1,0),feather(2,0),feather(3,4)],{rules:[{tags:[],reserve:2}]})
    group.manual={1:'pending'}
    assert.equal(previewRemoval(group,[2]).ids.length,0)
})

// Run the production worker protocol on real threads in Node.
function threadFactory(onStart) {
    const entry = new URL('../src/workers/artifact_match.worker.js',import.meta.url)
    const source = `
        import {parentPort} from 'node:worker_threads'
        globalThis.self = {postMessage: data => parentPort.postMessage(data)}
        await import('${entry.href}')
        parentPort.on('message', data => self.onmessage({data}))
    `
    return () => {
        const worker = new Worker(new URL('data:text/javascript,'+encodeURIComponent(source)))
        onStart()
        worker.on('message', data=>worker.onmessage({data}))
        worker.on('error', error=>worker.onerror(error))
        return worker
    }
}

test('四路鉴宝共用完整竞争池，保留库存顺序、跨部位储备与无效件，进度只统计一次',async t=>{
    let workers=0
    const client=createReviewClient(threadFactory(()=>workers++))
    t.after(()=>client.clear())
    const items=[feather(4,0), seed, feather(1,0), {...feather(2,0),position:'cup',mainTag:tag('elementalMastery',187)},
        {...seed,id:9,level:0}, feather(5,3), feather(3,5), feather(7,1)]
    const input={...full(items,{mode:'independent',priority:['雷电将军'],rules:[{tags:[],reserve:4}]},
        [role(),role('夜兰','cdmg')]),retention:true,manual:{7:'pending'},owners:{3:'夜兰'}}
    const progress=[]
    const report=await client.run(input,p=>progress.push(p))
    assert.equal(workers,4)
    assert.deepEqual(report,reviewInventory(input))
    assert.deepEqual(progress.at(-1),{done:items.length,total:items.length})
    assert.ok(progress.every((p,i)=>p.total===items.length && (!i || p.done>=progress[i-1].done)))
})

test('四路预览统一撤回，同一批任务可取消、重启和复用',async t=>{
    let workers=0
    const client=createReviewClient(threadFactory(()=>workers++))
    t.after(()=>client.clear())
    const items=[feather(1,0),feather(2,0),feather(3,4),feather(4,0),feather(5,1)]
    const input={...full(items,{rules:[{slot:'feather',tags:[],reserve:3}]}),retention:true,manual:{5:'pending'}}
    const preview=[1,2,4]
    const report=await client.run(input)
    const plan=await client.run({...input,preview})
    assert.deepEqual(plan,previewRemoval(input,preview))
    assert.equal(plan.ids.length,1)
    assert.equal(workers,4)
    const cancelled=client.run(input)
    client.cancel()
    await assert.rejects(cancelled,{name:'AbortError'})
    await assert.rejects(client.run({...input,policy:{...policy,clean:40}}),/清理门槛/)
    assert.deepEqual(await client.run(input),report)
    assert.deepEqual(await client.run({...input,items:[]}),{records:[],missing:[],pending:[]})
})
