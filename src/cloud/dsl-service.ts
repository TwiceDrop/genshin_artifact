import { watch } from 'vue'
import { cloudApi, cloudContextRevision } from '@/platform/cloud.mjs'
import { useAccountStore } from '@/store/pinia/account'

export interface DslOperationContext {
    service: { url: string; userId?: string }
    isCurrent: () => boolean
    checkService: () => Promise<boolean>
}

// 链接导入和整库更新共用同一份账号、服务及写入前复查逻辑。
export async function withDslService<T>(id: number, action: (context: DslOperationContext) => Promise<T>) {
    const account = useAccountStore()
    const revision = cloudContextRevision()
    let invalidated = false
    const invalidate = () => { invalidated = true }
    const isCurrent = () => {
        if (account.applyingCloud.value || account.currentAccountId.value !== id
            || cloudContextRevision() !== revision) invalidate()
        return !invalidated
    }

    const stop = watch([account.currentAccountId, account.reloadGeneration, account.applyingCloud], invalidate, { flush: 'sync' })
    window.addEventListener('mona-cloud-context-change', invalidate)
    try {
        if (!isCurrent()) return
        const config = await cloudApi('config')
        if (!isCurrent()) return
        const service = { url: config.url, userId: config.user?.id }
        const checkService = async () => {
            if (!isCurrent()) return false
            const latest = await cloudApi('config')
            if (latest.url !== service.url || latest.user?.id !== service.userId) invalidate()
            return isCurrent()
        }
        const result = await action({ service, isCurrent, checkService })
        if (isCurrent()) return result
    } catch (error) {
        if (isCurrent()) throw error
    } finally {
        stop()
        window.removeEventListener('mona-cloud-context-change', invalidate)
    }
}
