// Both backends consume the very same inventory, candidates and rotation.
// Detailed CPU rows are re-bound with verify=true by joint_batch.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {resolve} from 'node:path'
import {fileURLToPath} from 'node:url'
import {syntheticBatch} from '../native-joint.mjs'

const directory = new URL('../../docs/specs/native-rust-kernel/baseline/', import.meta.url)
const fields = ['expectation', 'non_critical', 'critical']
const run = (exe, args, body) => JSON.parse(execFileSync(exe, args, {
    input: JSON.stringify(body), encoding: 'utf8', maxBuffer: 128 * 1024 * 1024,
}))

export function nativeGpu(exe, adapter, {team,inventory,candidates}, detail=false) {
    return run(exe, ['score',String(adapter),...detail ? ['--detail'] : []], {team,inventory,candidates})
}

export function experiment(name, count) {
    const axis = {refund:'stellar-beacon', healing:'freeze-song', advance:'lunar', near:'lunar'}[name] ?? name
    const request = syntheticBatch(axis,count)
    const {team,inventory,candidates} = request
    if (name === 'advance') team.rotation.axis.timeline.find(e=>e.id==='normal-2-4').timeMs=16300
    if (name === 'healing' || name === 'refund') {
        const [role,co,actions] = name === 'healing' ? [2,4,14] : [0,6,10]
        team.rotation.axis.timeline.length=actions
        team.profiles[role].character.constellation=co
        team.rotation.characters[role].constellation=co
    }
    if (name === 'near') {
        // Reduce the DEF difference until the relevant totals are separated
        // by only a handful of representable doubles. Also test an exact tie.
        const current=candidates[0]
        const flower=inventory.find(a=>a.id===current[0][0])
        candidates.length=1
        for (const [index,delta] of [0,1e-8,1e-10,1e-11,1e-12,1e-13,1e-14].entries()) {
            const a=structuredClone(flower)
            a.id=2001+index
            const roll=a.sub_stats.find(([k])=>k==='DEFFixed')
            if (roll) roll[1]+=delta
            else if(a.sub_stats.length===4)a.sub_stats[3]=['DEFFixed',delta]
            else a.sub_stats.push(['DEFFixed',delta])
            inventory.push(a)
            const row=structuredClone(current)
            row[0][0]=a.id
            candidates.push(row)
        }
    }
    return request
}

function reference(name) {
    if (['near','healing','refund'].includes(name)) return
    const axis=name==='advance'?'lunar':name
    const data=JSON.parse(readFileSync(new URL('team-'+axis+'-scores.json',directory),'utf8'))
    return data[name==='advance'?16300:name==='lunar'?16400:0]
}

function order(rows) {
    return rows.map((r,i)=>({value:r.damage,i})).sort((a,b)=>b.value-a.value||a.i-b.i).map(x=>x.i)
}

function audit(cpu,gpu,adapter,name,count,checkOld) {
    const body=experiment(name,count)
    const actual=nativeGpu(gpu,adapter,body)
    const expected=run(cpu,[],body)
    const sample={...body,verify:true,detail:true,candidates:body.candidates.slice(0,4)}
    const a=nativeGpu(gpu,adapter,sample,true)
    const b=run(cpu,[],sample)
    const prior=checkOld?reference(name):null
    let maxAbs=0,maxRel=0,replayed=0,priorHits=0,legacyError=0
    const check=(v,w,where)=>{
        const abs=Math.abs(v-w),rel=abs/Math.max(1,Math.abs(w))
        assert.ok(Number.isFinite(v)&&Number.isFinite(w)&&rel<1e-10,name+' '+where+' '+v+' vs '+w)
        maxAbs=Math.max(maxAbs,abs)
        maxRel=Math.max(maxRel,rel)
    }
    assert.equal(actual.rows.length,body.candidates.length)
    assert.equal(b.verified,sample.candidates.length)
    for (const [i,row] of actual.rows.entries()) {
        const control=expected.rows[i]
        assert.deepEqual(row.ids,control.ids)
        assert.equal(row.branches,control.branches)
        for(const key of ['damage','dps','probability_mass','duration'])check(row[key],control[key],i+' '+key)
        for(const key of ['contributions','critical','non_critical']){
            for(const [r,v] of row[key].entries())check(v,control[key][r],i+' '+key+' role '+r)
        }
    }
    for(const [i,row] of a.rows.entries()){
        const control=b.rows[i]
        check(row.damage,actual.rows[i].damage,'detail')
        assert.equal(row.paths.length,control.paths.length)
        for(const [j,path] of row.paths.entries()){
            const {weight,report}=control.paths[j]
            check(path.weight,weight,'weight')
            check(path.duration,report.duration,'duration')
            assert.equal(path.hits.length,report.hits.length)
            for(const [k,hit] of path.hits.entries()){
                const other=report.hits[k]
                assert.equal(hit.role,other.role)
                assert.equal(hit.target,other.target)
                for(const field of fields)check(hit.damage[field],other.damage[field],
                    JSON.stringify({i,j,k,action:other.action,part:other.part,field}))
                replayed++
                if(prior&&i===0&&row.paths.length===1){
                    const old=prior.hits[k]
                    assert.equal(old[1],hit.role,name+' old hit '+k)
                    for(const [m,field] of fields.entries()){
                        const rel=Math.abs(hit.damage[field]-old[3+m])/Math.max(1,Math.abs(old[3+m]))
                        assert.ok(rel<1e-8,name+' old hit '+k+' '+field+' '+rel)
                        legacyError=Math.max(legacyError,rel)
                    }
                    priorHits++
                }
            }
        }
    }
    const cpuOrder=order(expected.rows),gpuOrder=order(actual.rows)
    const changed=cpuOrder.filter((n,i)=>n!==gpuOrder[i])
    const perSecond=us=>Math.round(actual.rows.length*1e6/us)
    const stats=actual.stats
    const summary={name,count:actual.rows.length,paths:stats.paths,replayed,priorHits,legacyError,maxAbs,maxRel,
        changed:changed.length,first:actual.rows[0].damage,
        cpu:perSecond(expected.evaluate_us+expected.prepare_us),
        mixed:perSecond(stats.elapsed_us),numericAndTransfer:perSecond(stats.gpu_and_transfer_us),
        open_us:actual.open_us,elapsed_us:stats.elapsed_us,peakBuffer:stats.peak_buffer_bytes,
        processPeak:stats.peak_working_set_bytes}
    if(name==='near'||changed.length){
        summary.order={cpu:cpuOrder.slice(0,12),gpu:gpuOrder.slice(0,12)}
        summary.delta=actual.rows.slice(0,8).map((r,i)=>[
            expected.rows[i].damage-expected.rows[0].damage,r.damage-actual.rows[0].damage,
        ])
    }
    return summary
}

if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
    const [cpu,gpu,id,...options]=process.argv.slice(2)
    const names=options.filter(x=>x!=='--native-only')
    assert.ok(cpu&&gpu&&id,'Usage: node compare.mjs <cpu> <gpu> <adapter> [cases...]')
    const adapters=run(gpu,['devices'],{})
    console.log(JSON.stringify(adapters))
    for(const name of names.length?names:['lunar','advance','freeze-song','stellar-beacon','healing','refund','near']){
        const count=Number(process.env.KUUTAR_GPU_ROWS??128)
        console.log(JSON.stringify(audit(cpu,gpu,Number(id),name,count,!options.includes('--native-only'))))
    }
}
