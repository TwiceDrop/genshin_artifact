// Loaded only in the isolated browser used by the local comparison harness.
// The public numerical executors and original WGSL run unmodified.
import {createWebGpuNumericExecutor} from './team-dps-webgpu.mjs'
import {createCpuNumericExecutor} from './team-dps-cpu-numeric.mjs'
import {createStochasticExecutor,executeStochasticBatch} from './team-dps-stochastic-executor.mjs'

async function run(){
    const adapter=await navigator.gpu?.requestAdapter({powerPreference:'high-performance'})
    if(!adapter)throw Error('No WebGPU adapter')
    const {vendor,architecture,description,device:deviceID,isFallbackAdapter}=adapter.info
    if(isFallbackAdapter||/swiftshader/i.test(architecture+' '+description))throw Error('Software WebGPU adapter')
    const device=await adapter.requestDevice()
    const failures=[]
    device.addEventListener('uncapturederror',e=>failures.push(e.error.message))
    const {program,count,stride,encoded}=JSON.parse(await (await fetch('./case')).text(),
        (_,x)=>x?.numericLiteral!==undefined?Number(x.numericLiteral):x)
    const inputs=new Float64Array(encoded)
    const width=program.outputs.length
    const segments=[]
    const allocated=new Map()
    let readbackMs=0
    let peakBytes=0
    let resident=0
    // Compare all outputs before allowing them to influence a later state.
    async function compute(index,segment,data,rows){
        let gpu=allocated.get(index)
        if(!gpu){
            gpu=await createWebGpuNumericExecutor(device,segment.program)
            allocated.set(index,gpu)
            resident+=gpu.stats.instructionBytes+gpu.stats.outputs*4
        }
        const cpu=createCpuNumericExecutor(segment.program)
        const expected=cpu.evaluateBatch(data,rows,segment.stride)
        const required=8*rows*(segment.stride+gpu.stats.registers+2*gpu.stats.outputs)+16
        peakBytes=Math.max(peakBytes,resident+required)
        const start=performance.now()
        const actual=await gpu.evaluate(data,rows)
        readbackMs+=performance.now()-start
        if(failures.length)throw Error(failures.join('\n'))
        let max=0
        if(actual.length!==expected.length)throw Error('Length mismatch in segment '+index)
        for(let i=0;i<actual.length;i++){
            if(Object.is(actual[i],expected[i]))continue
            const rel=Math.abs(actual[i]-expected[i])/Math.max(1,Math.abs(expected[i]))
            if(!Number.isFinite(rel)||rel>1e-10)throw Error(
                'Segment '+index+', output '+i+' '+actual[i]+' vs '+expected[i])
            max=Math.max(max,rel)
        }
        segments.push({index,rows,values:actual.length,nodes:gpu.stats.nodes,max})
        return actual
    }
    try{
        let values
        if(program.nodes.some(n=>n.op==='bernoulli')){
            const executor=createStochasticExecutor(program,{
                ratios:[{output:width-1,numerator:0,denominator:width-2}],
            })
            const result=await executeStochasticBatch(executor,inputs,count,compute)
            values=result.results.flatMap(row=>row.values)
        }else{
            values=Array.from(await compute(0,{program,stride},inputs,count))
        }
        return {adapter:{vendor,architecture,description,deviceID},values,segments,readbackMs,peakBytes}
    } finally{
        for(const gpu of allocated.values())gpu.destroy()
        device.destroy()
    }
}

const result=await run().catch(error=>({error:String(error.stack??error)}))
await fetch('./result',{method:'POST',body:JSON.stringify(result)})
