import {reactive, ref} from 'vue'
import backend from './backend'
import {useAccountStore} from './pinia/account'
import {detachDraftHistory} from './single-calculation-draft'
import {createCalculationHistory} from '../algorithms/calculation-history.mjs'

export const calculationState=reactive<any>({accounts:{},active:null})
type CalculationNoticeTone = 'error' | 'success' | 'warning' | 'info'
export const calculationNotices = ref<{ id: number; type: CalculationNoticeTone; message: string; duration?: number }[]>([])
let nextNoticeId = 0

export function showCalculationNotice(type: CalculationNoticeTone, message: string) {
    calculationNotices.value.push({ id: ++nextNoticeId, type, message })
}

export function showProgressNotice(message: string) {
    const notice = reactive({ id: ++nextNoticeId, type: 'info' as const, message, duration: Infinity })
    calculationNotices.value.push(notice)
    return {
        update(text: string) { notice.message = text },
        close() { dismissCalculationNotice(notice.id) },
    }
}

export function dismissCalculationNotice(id: number) {
    calculationNotices.value = calculationNotices.value.filter(notice => notice.id !== id)
}

export const calculationHistory=createCalculationHistory({storage:backend,state:calculationState,
    notify:(type:'error'|'success',message:string,accountId:number)=>{
        if (useAccountStore().currentAccountId.value === accountId) {
            showCalculationNotice(type, message)
        }
    },
})

export async function removeCalculationRecords(accountId: number, ids: number[]) {
    const removed = await calculationHistory.removeRecords(accountId, ids)
    if (removed.length) detachDraftHistory(accountId, removed)
}
