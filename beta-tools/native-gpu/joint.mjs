// Drive the actual joint optimizer, including filtering, progress budgets,
// candidate scoring and final exact reconstruction of each winner.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {experiment} from './compare.mjs'

const [cpu,gpu,id]=process.argv.slice(2)
assert.ok(cpu&&gpu&&id,'Usage: node joint.mjs <cpu> <gpu> <adapter>')
const run=(exe,args,body)=>JSON.parse(execFileSync(exe,args,{
    input:JSON.stringify(body),encoding:'utf8',maxBuffer:128*1024*1024,
}))

function check(name,options){
    const {team,inventory}=experiment(name,1)
    const roles=team.profiles.map((p,r)=>r<2?
        {locked_ids:p.artifacts.filter(a=>a.slot!=='Sand').map(a=>a.id)}:{lock_current:true})
    const request={operation:'joint',team,inventory,roles,limit:3,...options}
    const result=run(gpu,['execute',id],request)
    const expected=run(cpu,[],request)
    for(const key of ['baseline','results','complete','cancelled','timed_out','global_optimum',
        'search_stop_reason','rechecked','evaluated','matched','pruned_by_set']){
        assert.deepEqual(result[key],expected[key],name+' '+key)
    }
    assert.equal(result.backend,'rust_cpu_events_d3d11_f64')
    console.log(JSON.stringify({name,count:result.evaluated,retained:result.rechecked,
        reason:result.search_stop_reason,objective:result.objective,metric:result.metric,
        first:result.results[0]?.value,cpu_us:expected.evaluate_us,gpu_us:result.evaluate_us}))
}

check('lunar',{detail:true})
check('lunar',{metric:'non_critical',objective:'dps',max_evaluations:3})
check('lunar',{time_limit_ms:0})
check('lunar',{roles:undefined,max_evaluations:257,filter:{excluded_ids:[1003,1103]}})
check('healing',{metric:'critical'})
check('refund',{objective:'dps',max_evaluations:2})
check('stellar-vortex',{roles:undefined,max_evaluations:132})
