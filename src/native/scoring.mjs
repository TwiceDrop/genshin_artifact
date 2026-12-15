import { nativeInput } from './input.mjs'

const infusion = value => value === 'None' ? null : value

export function curveRequest({input, reaction, fumo, options}) {
    return { operation: 'curve', input: nativeInput(input), skill: input.skill,
        reaction, infusion: infusion(fumo), options }
}

export function scoreRequest({input, objective, basis, sets, constraints, search}) {
    const target = objective.kind === 'dsl'
        ? { kind: 'dsl', source: input.target_function.dsl_source }
        : { ...objective, skill: input.skill, infusion: infusion(objective.infusion) }
    return { operation: 'dynamic_score', input: nativeInput(input), objective: target,
        basis, sets, constraints, search }
}

// The existing views own cancellation, caches and stale-request handling.
// Keep their message interface while submitting the whole job from the host
// WebView, where the Tauri and Capacitor transports are available.
export function nativeScoringTask(run, kind) {
    let controller
    return {
        terminate() {
            controller?.abort()
            controller = undefined
        },
        async postMessage(data) {
            this.terminate()
            const current = controller = new AbortController()
            const send = message => {
                if (controller === current) this.onmessage?.({ data: { ...message, id: data.id } })
            }
            try {
                if (kind === 'curve') {
                    let received = 0
                    const onProgress = ({detail}) => {
                        if (detail?.point?.rolls !== received) return
                        received++
                        send({type: 'progress', ...detail})
                    }
                    const result = await run(curveRequest(data), {signal:current.signal,onProgress})
                    if (result.cancelled) return
                    // A transport may deliver the last progress event after
                    // completion. Publish any remaining completed points once.
                    for (const point of result.points.slice(received)) {
                        onProgress({detail:{point, evaluations:result.evaluations}})
                    }
                    send({type:'done',evaluations:result.evaluations})
                } else {
                    const result = await run(scoreRequest(data.request), {
                        signal:current.signal,
                        onProgress:({detail}) => { if (detail) send({type:'progress',progress:detail}) },
                    })
                    if (result.cancelled) return
                    send({type:'result',result:{...result, conditions:data.request}})
                }
            } catch (error) {
                send({type:'error',message:error.message,error:{message:error.message,stack:error.stack}})
            }
        },
    }
}
