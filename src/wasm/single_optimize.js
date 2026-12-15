import { runSingleOptimizeWorker } from './single-optimize-task.mjs'
import { nativeEnabled } from '../native/client.mjs'
import { nativeSingleOptimize } from '../native/optimize.mjs'

export async function wasmSingleOptimize(optimizeConfig, artifacts, options = {}) {
    if (nativeEnabled()) return nativeSingleOptimize(optimizeConfig, artifacts, options)
    options.onDebug?.({phase:'worker-creating',entry:'optimize_artifact.js'})
    // Webpack recognizes workers only when new URL is directly inside new Worker.
    // Extracting the URL into a variable emits an unbundled module as a raw asset.
    const worker = new Worker(new URL('@worker/optimize_artifact.js', import.meta.url))
    return runSingleOptimizeWorker(worker, optimizeConfig, artifacts, options)
}
