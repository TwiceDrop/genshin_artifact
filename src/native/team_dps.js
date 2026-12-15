import { nativeRequest } from './client.mjs'
import { runNativeTeam } from './native-team.mjs'

export function teamDps(input, artifacts, { mode='optimize', signal, stopSignal, onProgress, threads }={}) {
    return runNativeTeam(input, artifacts, { mode, signal, stopSignal, onProgress, threads }, nativeRequest)
}
