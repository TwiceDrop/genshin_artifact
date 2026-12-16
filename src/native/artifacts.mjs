import { nativeRequest } from './client.mjs'
import { nativeArtifact, nativeInput } from './input.mjs'

export function nativeBonusPerStat(input) {
    return nativeRequest({ operation: 'bonus_per_stat', input: nativeInput(input), goal: input.tf })
}

// The existing callers already supply converted artifact and target interfaces.
export function nativePotential(inventory, pf, options) {
    return nativeRequest({ operation: 'potential', inventory: inventory.map(nativeArtifact), pf }, options)
}

export function nativeArtifactRank(character, weapon, goal, inventory, options) {
    const input = nativeInput({ character, weapon, artifacts: [], buffs: [] })
    return nativeRequest({ operation: 'artifact_rank', input, goal, inventory: inventory.map(nativeArtifact) }, options)
}

export async function nativeTheoreticalSet(input, goal, { seed, ...options } = {}) {
    const source = nativeInput({ ...input, artifacts: [] })
    const report = await nativeRequest({ operation: 'theoretical_set', input: source, goal, seed }, options)
    if (report.cancelled) throw new DOMException('Cancelled', 'AbortError')
    return report.results
}
