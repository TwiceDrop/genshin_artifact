import { shallowRef, watchEffect } from 'vue'

// Synchronous reads inside load establish Vue dependencies. Invalidate the
// previous host request on changes and when the scope is disposed. Inline
// results preserve the original error for Vue's application error handler.
export function latest(load, pending = null, flush = 'pre') {
    const result = shallowRef(pending)
    watchEffect(async invalidate => {
        const job = new AbortController()
        invalidate(() => job.abort())
        result.value = pending
        try {
            const value = await load(job.signal)
            if (!job.signal.aborted) result.value = value
        } catch (error) {
            if (!job.signal.aborted || error?.name !== 'AbortError') throw error
        }
    }, { flush })
    return result
}

// Panel views wait until after rendering and show errors in the panel.
export function useNativeResult(load) {
    return latest(async signal => {
        try {
            return { value: await load(signal), error: '', pending: false }
        } catch (error) {
            return { value: null, error: error?.message || String(error), pending: false }
        }
    }, { value: null, error: '', pending: true }, 'post')
}
