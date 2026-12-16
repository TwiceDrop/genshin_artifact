// Isolate the released composition and its original WebGPU numerical graph.
// No app profile, application port or stored inventory is used.
import assert from 'node:assert/strict'
import {randomUUID} from 'node:crypto'
import {once} from 'node:events'
import {spawn} from 'node:child_process'
import {createServer} from 'node:http'
import {mkdirSync,mkdtempSync,readFileSync,realpathSync,rmSync} from 'node:fs'
import {dirname,basename} from 'node:path'
import {fileURLToPath} from 'node:url'
import {fixture} from '../interface-audit-7108.mjs'
import {api} from '../runtime-team-dps-graph.mjs'
import {capturedTeamGraph} from '../../beta-data/team-dps-graph-reader.mjs'
import {createTeamDpsEvaluator} from '../../beta-data/team-dps-evaluator.mjs'
import {compileTeamDpsExpression,createTeamProgramCodec,createTeamDpsScoreModel} from '../../beta-data/team-dps-program.mjs'
import {createTeamDpsComputation} from '../../beta-data/team-dps-computation.mjs'
import {experiment,nativeGpu} from './compare.mjs'

const [exe,id,chrome,...names]=process.argv.slice(2)
assert.ok(chrome,'Usage: node legacy.mjs <gpu exe> <adapter> <path to Chrome> [cases...]')
const root=new URL('../../beta-data/',import.meta.url)
const read=name=>JSON.parse(readFileSync(new URL('team-dps-native/'+name+'.json',root),'utf8'))
const resources={capture:capturedTeamGraph,libraries:[read('native-functions'),read('extension-functions')],extensionSlots:read('extension-slots')}
const sources=new Map(['webgpu','numeric-program','cpu-numeric','numeric-rules','f64-wgsl','stochastic-executor','exact-vector']
    .map(name=>'team-dps-'+name+'.mjs').map(name=>[name,readFileSync(new URL(name,root))]))
sources.set('legacy-browser.mjs',readFileSync(new URL('./legacy-browser.mjs',import.meta.url)))

async function browser(payload) {
    const cache=fileURLToPath(new URL('../../.cache/test/native-gpu/',import.meta.url))
    mkdirSync(cache,{recursive:true})
    const profile=mkdtempSync(cache+'chrome-')
    const prefix='/'+randomUUID()+'/'
    const {promise,resolve,reject}=Promise.withResolvers()
    const server=createServer(async (request,response)=>{
        try {
            const file=request.url.startsWith(prefix)?request.url.slice(prefix.length):undefined
            if(file===''){
                response.setHeader('Content-Type','text/html')
                response.end('<!doctype html><meta charset="utf-8"><script type="module" src="./legacy-browser.mjs"></script>')
            }else if(sources.has(file)){
                response.setHeader('Content-Type','text/javascript')
                response.end(sources.get(file))
            }else if(file==='case'){
                response.setHeader('Content-Type','application/json')
                // The existing graph includes numeric infinities in inactive
                // branches. JSON's default null substitution would change it.
                response.end(JSON.stringify(payload,(_,x)=>
                    typeof x==='number'&&(!Number.isFinite(x)||Object.is(x,-0))
                        ? {numericLiteral:Object.is(x,-0)?'-0':String(x)}:x))
            }else if(file==='result'&&request.method==='POST'){
                const chunks=[]
                for await(const chunk of request)chunks.push(chunk)
                response.end('ok')
                const x=JSON.parse(Buffer.concat(chunks))
                if(x.error)reject(Error(x.error))
                else resolve(x)
            }else{
                response.statusCode=404
                response.end()
            }
        }catch(e){response.destroy();reject(e)}
    })
    server.listen(0,'127.0.0.1')
    await once(server,'listening')
    const url='http://127.0.0.1:'+server.address().port+prefix
    const child=spawn(chrome,['--headless','--no-first-run','--no-default-browser-check','--disable-background-networking',
        '--disable-sync','--user-data-dir='+profile,url],{windowsHide:true,stdio:['ignore','ignore','pipe']})
    let diagnostic=''
    child.stderr.on('data',s=>{diagnostic=(diagnostic+s).slice(-1000)})
    child.once('error',reject)
    child.once('exit',code=>reject(Error('Chromium exited '+code+' '+diagnostic)))
    const timer=setTimeout(()=>reject(Error('Chromium timed out '+diagnostic)),120000)
    try{return await promise}
    finally{
        clearTimeout(timer)
        if(child.pid&&child.exitCode===null&&child.signalCode===null){
            const exit=once(child,'exit')
            child.kill()
            await exit
        }
        server.closeAllConnections()
        server.close()
        // Only remove the isolated directory created by this invocation.
        const target=realpathSync(profile)
        assert.equal(dirname(target),realpathSync(cache))
        assert.equal(basename(target),basename(profile))
        rmSync(target,{recursive:true,maxRetries:8,retryDelay:180})
    }
}

function profiles({team}) {
    const {axis,characters}=team.rotation
    const original=axis.members.map(({character},i)=>{
        const p=fixture(character)
        // Keep the requested talent indices even for a synthetic C4/C6
        // probability probe that intentionally preserves level 10 talents.
        p.character={...characters[i],params:p.character.params}
        p.artifacts=team.profiles[i].artifacts
        return p
    })
    return {single_interfaces:original,team_dps:{axis,enemy_count:1,damage_scope:'all',enemy:team.profiles[0].enemy}}
}

async function compare(name,count) {
    const request=experiment(name,count)
    const {inventory,candidates}=request
    const native=nativeGpu(exe,Number(id),request)
    const legacy=profiles(structuredClone(request))
    const model=compileTeamDpsExpression(api,legacy,inventory,resources)
    const score=createTeamDpsScoreModel(model)
    const codec=createTeamProgramCodec(score,inventory)
    const cpu=createTeamDpsComputation(model,inventory)
    const direct=createTeamDpsEvaluator(api,legacy)
    const byID=new Map(inventory.map(a=>[a.id,a]))
    const result=await cpu.score(candidates)
    cpu.dispose()
    const old=await browser({program:score.program,count:candidates.length,stride:4*score.stride,
        encoded:Array.from(codec.encode(candidates))})
    const web=codec.decode(new Float64Array(old.values),candidates.length)
    let max=0
    const check=(x,y,field)=>{
        const rel=Math.abs(x-y)/Math.max(1,Math.abs(y))
        assert.ok(Number.isFinite(rel)&&rel<1e-8,[name,field,x,y,rel].join(' '))
        max=Math.max(max,rel)
    }
    for(const [i,row] of web.entries()){
        const baseline=result.results[i]
        const gpu=native.rows[i]
        for(const key of ['expectation','non_critical','critical','dps','duration'])check(row[key],baseline[key],i+' old '+key)
        for(const [j,who] of row.character_damage.entries()){
            for(const key of ['expectation','non_critical','critical']){
                check(who[key],baseline.character_damage[j][key],i+' role '+j+' '+key)
                check(who[key],gpu[key==='expectation'?'contributions':key][j],i+' native role '+j+' '+key)
            }
        }
        check(row.expectation,gpu.damage,i+' total')
        check(row.dps,gpu.dps,i+' dps')
        if(gpu.branches===1){
            const reference=direct.evaluate(candidates[i].map(ids=>ids.map(key=>byID.get(key))))
            check(row.expectation,reference.expectation,i+' direct')
        }
    }
    const rank=values=>values.map((value,i)=>({value,i})).sort((a,b)=>b.value-a.value||a.i-b.i).map(x=>x.i)
    const order={cpu:rank(result.results.map(r=>r.expectation)),web:rank(web.map(r=>r.expectation)),
        native:rank(native.rows.map(r=>r.damage))}
    const moved=order.cpu.filter((v,i)=>v!==order.native[i]).length
    assert.deepEqual(order.web,order.cpu)
    console.log(JSON.stringify({name,count:candidates.length,max,adapter:old.adapter,segments:old.segments,
        peakBufferBytes:old.peakBytes,computeAndReadbackMs:old.readbackMs,moved,
        ...(name==='near'||moved?{order,oldDamage:web.map(r=>r.expectation),
            nativeDamage:native.rows.map(r=>r.damage)}:{})}))
}

for(const name of names.length?names:['lunar','freeze-song','stellar-beacon']){
    await compare(name,Number(process.env.KUUTAR_GPU_ROWS??4))
}
