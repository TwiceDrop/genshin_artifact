import { computed, reactive, ref } from 'vue'
import { useAccountStore } from './pinia/account'
import { useMiyousheStore } from './pinia/miyoushe'
import { createLoadoutQueue } from '../algorithms/artifact-loadout-queue.mjs'
import { createArtifactLoadout } from '../algorithms/artifact-loadout-export.mjs'
import desktop from '../native/desktop.cjs'

const queues = new Map()
const owner = computed(() => JSON.stringify([useAccountStore().currentAccountId.value, useMiyousheStore().selectedUid.value]))
export const loadouts = computed(() => {
    if (!queues.has(owner.value)) {
        const entries = reactive([])
        queues.set(owner.value, { ...createLoadoutQueue(entries), result: ref(null) })
    }
    return queues.get(owner.value)
})
export const queueOpen = ref(false)
export const queueError = ref('')
export const adding = ref(false)
export const running = ref(false)
export const busy = computed(() => adding.value || running.value)
export const canLaunch = desktop.isTauri()
export const chooseBetterGI = choose => desktop.loadout(choose ? 'choose' : 'locate')

export async function enqueueBuilds(builds) {
    if (busy.value) return
    const target = loadouts.value
    adding.value = true
    queueError.value = ''
    try {
        // Capture each inventory ID before the first asynchronous panel response.
        const rows = await Promise.all(builds.map(async build => {
            const ids = build.items.map(item => item.id)
            const plan = await createArtifactLoadout(build)
            return { ids, role: plan.characters[0] }
        }))
        target.add(rows)
        target.result.value = null
    } catch (error) {
        queueError.value = String(error.message ?? error)
    } finally {
        adding.value = false
        if (target === loadouts.value) queueOpen.value = true
    }
}

// The job outlives the view that submitted it. Serialize status and stop requests.
let stopRequested = false
export function stopLoadout() { stopRequested = true }
export async function launchLoadout(path) {
    if (busy.value) return
    const target = loadouts.value
    running.value = true
    stopRequested = false
    queueError.value = ''
    target.result.value = null
    try {
        const job = await desktop.loadout('start', {expectedExe: path, plan: target.plan()})
        if (!job) throw new Error('游戏内穿戴需要 BetterGI 0.68.0，请选择 BetterGI.exe。')
        target.result.value = job
        while (['queued', 'running'].includes(target.result.value.status)) {
            await new Promise(resolve => setTimeout(resolve, 600))
            try {
                const result = await desktop.loadout(stopRequested ? 'stop' : 'status', {batch: job.batchId})
                target.result.value = { ...target.result.value, ...result }
                queueError.value = ''
            } catch (error) {
                queueError.value = String(error.message ?? error)
                if (stopRequested) stopRequested = false
            }
        }
    } catch (error) {
        queueError.value = String(error.message ?? error)
    } finally {
        running.value = false
    }
}
