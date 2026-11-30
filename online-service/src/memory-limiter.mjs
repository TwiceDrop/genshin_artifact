// Fixed window counter per key, held only in this process: the key (a client address) is never stored or logged.
import { ApiError } from './errors.mjs'

export function createMemoryLimiter(clock, maximum, seconds, message) {
    let current = -1
    const hits = new Map()
    return address => {
        const now = clock().getTime(), window = Math.floor(now / (seconds * 1000))
        if (window !== current) { hits.clear(); current = window }
        const count = (hits.get(address) || 0) + 1
        hits.set(address, count)
        if (count > maximum) throw new ApiError(429, 'RATE_LIMITED', message,
            { retryAfterSeconds: Math.ceil(((window + 1) * seconds * 1000 - now) / 1000) })
    }
}
