import { analyzePotential } from '../algorithms/artifact-potential.mjs'

self.onmessage = ({ data: { id, request } }) => {
    try {
        const result = analyzePotential(request.item, request.mode)
        self.postMessage({ type: 'result', id, result })
    } catch (error) {
        self.postMessage({ type: 'error', id, error: { message: error.message, stack: error.stack } })
    }
}
