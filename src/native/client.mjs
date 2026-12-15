// Only the isolated native build opts in. A missing host in that build is a
// visible transport error. This module imports no calculator or legacy kernel.
import { Capacitor, registerPlugin } from '@capacitor/core'
import windows from './desktop.cjs'

export const nativeEnabled = () => process.env.VUE_APP_KUUTAR_NATIVE === '1'
const android = registerPlugin('KuutarCore')

const mobile = {
    devices: () => android.devices(),
    cancel: id => android.cancel({ id }),
    async open(notify) {
        const listener = await android.addListener('progress', notify)
        return { run: async job => (await android.calculate(job)).result, close: () => listener.remove() }
    },
}

function host() {
    if (windows.isTauri()) return windows
    if (Capacitor.getPlatform() === 'android') return mobile
    throw Object.assign(new Error('Native calculation host unavailable'), { stage: 'ipc', field: 'platform' })
}

function failure(error) {
    if (error instanceof Error && !error.data?.stage) return error
    const detail = error?.data?.stage ? error.data : error
    const { stage, field, reason } = detail || {}
    if (!stage) return new Error(String(error?.message ?? error), { cause: error })
    return Object.assign(new Error('[' + stage + '] ' + field + ' ' + reason, { cause: error }), { stage, field, reason })
}

export function createNativeClient(transport) {
    return async (request, { signal, onProgress, backend = 'cpu', adapter = null } = {}) => {
        if (signal?.aborted) throw new DOMException('Cancelled', 'AbortError')
        const id = crypto.randomUUID()
        let channel, cancelFailure, cancellation
        const abort = () => {
            cancellation = transport.cancel(id).catch(error => { cancelFailure = error })
        }
        try {
            channel = await transport.open(event => {
                if (event.id === id) onProgress?.(event.progress)
            })
            if (signal?.aborted) throw new DOMException('Cancelled', 'AbortError')
            signal?.addEventListener('abort', abort, { once: true })
            const result = await channel.run({ id, request, backend, adapter })
            await cancellation
            if (cancelFailure) throw cancelFailure
            return result
        } catch (error) {
            throw failure(error)
        } finally {
            signal?.removeEventListener('abort', abort)
            await channel?.close?.()
        }
    }
}

export async function nativeDevices() {
    try { return await host().devices() } catch (error) { throw failure(error) }
}

export async function nativeRequest(request, options) {
    return createNativeClient(host())(request, options)
}
