// The usage stats page and the feedback page share one admin token (secrets/usage_stats_admin_token).
import { ApiError } from './errors.mjs'
import { sameSecret } from './crypto.mjs'

export function requireAdminToken(config, header, message) {
    const expected = config.usageStatsAdminToken
    const given = typeof header === 'string' && header.startsWith('Bearer ') ? header.slice(7) : ''
    // An unset token closes the page rather than opening it to an empty Authorization header.
    if (!expected || !given || !sameSecret(given, expected)) throw new ApiError(401, 'UNAUTHORIZED', message)
}
