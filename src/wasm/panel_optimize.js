import {runSingleOptimizeWorker} from './single-optimize-task.mjs'
import {nativeEnabled} from '../native/client.mjs'
import {nativePanelOptimize} from '../native/optimize.mjs'

export function wasmPanelOptimize(config,artifacts,options={}) {
    if (nativeEnabled()) return nativePanelOptimize(config, artifacts, options)
    const worker=new Worker(new URL('@worker/panel_optimization.js',import.meta.url))
    return runSingleOptimizeWorker(worker,config,artifacts,options)
}
