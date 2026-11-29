import { tiersByStar } from '@/algorithms/artifact-roll-tiers.mjs'
import { artifactRollValue } from '@/algorithms/artifact-substat-rolls.mjs'
import { subStats } from '@/constants/artifact'
import { convertArtifactStatName } from '@/utils/converter'
import { randomElement, randomIntBetween } from '@/utils/random'

function randomTier(star, key) {
    return randomIntBetween(0, tiersByStar[star][key].length)
}

export function randomInitialSubstats(star, lineCount, mainStat) {
    const available = subStats.filter(stat => stat !== mainStat)
    return Array.from({ length: lineCount }, () => {
        const index = randomIntBetween(0, available.length)
        const name = available.splice(index, 1)[0]
        const key = convertArtifactStatName(name)
        const baseTier = randomTier(star, key)
        const history = [baseTier]
        return { name, baseTier, history, value: artifactRollValue(star, key, history) }
    })
}

export function randomSubstatUpgrades(star, total, initialRows) {
    const rows = initialRows.map(({ name, baseTier }) => ({
        name, baseTier, key: convertArtifactStatName(name), history: [baseTier],
    }))
    for (let roll = rows.length; roll < total; roll++) {
        const row = randomElement(rows)
        row.history.push(randomTier(star, row.key))
    }
    return rows.map(({ name, baseTier, key, history }) => ({
        name, baseTier, history, value: artifactRollValue(star, key, history),
    }))
}
