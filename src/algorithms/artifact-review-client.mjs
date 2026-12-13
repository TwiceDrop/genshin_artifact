import {removalSteps} from './artifact-retention.mjs'
import {createScoreWorkerClient} from './artifact-score/worker-client.mjs'

const WIDTH = 4

// Keep similar workloads even across lanes. Within each enhancement stage,
// adjacent items of one slot can share the same ranking index in a worker.
function partition(items) {
    const stages = new Map()
    for (const item of items) {
        const key = Math.floor(item.level/4) + '/' + item.normalTags.length
        if (!stages.has(key)) stages.set(key,[])
        stages.get(key).push(item)
    }
    const groups = Array.from({length:Math.min(WIDTH,items.length)},()=>[])
    let offset = 0
    for (const group of stages.values()) {
        group.sort((a,b)=>a.position.localeCompare(b.position))
        const size = Math.floor(group.length/groups.length)
        const extra = group.length%groups.length
        let start=0
        for (let i=0;i<groups.length;i++) {
            const end = start + size + Number((i-offset+groups.length)%groups.length<extra)
            for (;start<end;start++) groups[i].push(group[start].id)
        }
        offset = (offset+extra)%groups.length
    }
    return groups
}

export function createReviewClient(makeWorker) {
    const lanes = Array.from({length:WIDTH},()=>createScoreWorkerClient(makeWorker,0))
    let sequence = 0
    function cancel() {
        sequence++
        for (const lane of lanes) lane.cancel()
    }
    async function review(request,onProgress) {
        const only = request.ids && new Set(request.ids)
        const items = only ? request.items.filter(a=>only.has(a.id)) : request.items
        const groups = partition(items)
        const completed = groups.map(()=>0)
        function advance(index,done) {
            if (completed[index]===done) return
            completed[index]=done
            onProgress?.({done:completed.reduce((a,b)=>a+b,0),total:items.length})
        }
        // Only restrict which pieces get evaluated. Owners, inventory and
        // rules stay complete, including reserves spanning multiple slots.
        const parts = await Promise.all(groups.map(async (ids,i)=>{
            const part = await lanes[i].run({...request,ids},p=>advance(i,p.done))
            advance(i,ids.length)
            return part
        }))
        const records = new Map()
        for (const part of parts) for (const row of part.records) records.set(row.id,row)
        return {records:items.map(a=>records.get(a.id)),missing:request.missing,pending:parts[0]?.pending ?? []}
    }
    async function run(request,onProgress) {
        cancel()
        const id=sequence
        try {
            if (!request.preview) return await review(request,onProgress)
            const {preview,...input}=request
            const steps=removalSteps(input,preview)
            let step=steps.next(), offset=0
            while (!step.done) {
                const part=await review(step.value,({done,total})=>onProgress?.({done:offset+done,total:offset+total}))
                if (sequence!==id) throw Object.assign(new Error('动态评分已取消'),{name:'AbortError'})
                offset+=part.records.length
                step=steps.next(part)
            }
            return step.value
        } catch (error) {
            if (sequence===id) cancel()
            throw error
        }
    }
    function clear() {
        cancel()
        for (const lane of lanes) lane.clear()
    }
    return {run,cancel,clear}
}
