import { displayValue } from './artifact-score/rules.mjs'
import { tiersByStar } from './artifact-roll-tiers.mjs'

export const artifactLevelCaps = [0, 4, 4, 12, 16, 20]
const initialCounts = [[], [0], [0, 1], [1, 2], [2, 3], [3, 4]]

export function artifactRollBudgets(star, level) {
    return initialCounts[star].map(count => count + Math.floor(level / 4))
}

function maxLineRolls(star) {
    return Math.max(1, artifactRollBudgets(star, artifactLevelCaps[star]).at(-1) - 3)
}

export function artifactRollValue(star, key, rolls) {
    const tiers = tiersByStar[star][key]
    return displayValue(key, rolls.reduce((sum, tier) => sum + tiers[tier], 0))
}

const historyTables = new Map()

function matchingRolls(star, key, value) {
    if (value === 0) return [[]]
    if (!Number.isFinite(value) || value < 0) return []

    const tiers = tiersByStar[star][key]
    if (!historyTables.has(tiers)) {
        const table = new Map()
        const limit = maxLineRolls(star)
        function visit(history, firstTier, sum) {
            if (history.length) {
                const shown = displayValue(key, sum)
                if (!table.has(shown)) table.set(shown, [])
                table.get(shown).push({ history, sum })
            }
            if (history.length === limit) return
            for (let tier = firstTier; tier < tiers.length; tier++) {
                visit([...history, tier], tier, sum + tiers[tier])
            }
        }
        visit([], 0, 0)
        historyTables.set(tiers, table)
    }

    const shown = displayValue(key, value)
    const matches = historyTables.get(tiers).get(shown) ?? []
    const same = expected => Math.abs(value - expected) <= 8 * Number.EPSILON * Math.abs(expected)
    return matches.filter(match => same(shown) || same(match.sum)).map(match => match.history)
}

export function hasSubstatConflict(mainKey, keys) {
    return keys.includes(mainKey) || new Set(keys).size !== keys.length
}

export function analyzeArtifactSubstats(star, level, mainKey, rows) {
    const budgets = artifactRollBudgets(star, level)
    const maxTotal = budgets.at(-1)
    const lineRange = [Math.min(4, budgets[0]), Math.min(4, maxTotal)]
    const options = rows.map(row => row ? row.histories ?? matchingRolls(star, row.key, row.value) : [[]])
    const active = rows.filter(row => row && row.value !== 0)
    const conflict = hasSubstatConflict(mainKey, active.map(row => row.key))
    const invalidRows = options.flatMap((histories, index) => histories.length ? [] : [index])
    const allowedTotals = budgets.filter(total => Math.min(4, total) === active.length)
    const counts = options.map(histories => [...new Set(histories.map(history => history.length))])
    const supportedCounts = counts.map(() => new Set())
    const totals = new Set()

    function visit(index, total, chosen) {
        if (total > maxTotal) return
        if (index === counts.length) {
            if (!allowedTotals.includes(total)) return
            totals.add(total)
            chosen.forEach((count, row) => supportedCounts[row].add(count))
            return
        }
        for (const count of counts[index]) visit(index + 1, total + count, [...chosen, count])
    }
    if (allowedTotals.length) visit(0, 0, [])

    const candidates = totals.size
        ? options.map((histories, index) => histories.filter(history => supportedCounts[index].has(history.length)))
        : options
    const countBounds = candidates.map(histories => {
        const values = histories.map(history => history.length)
        return values.length ? [Math.min(...values), Math.max(...values)] : [0, 0]
    })
    const sumBounds = [0, 1].map(bound => countBounds.reduce((sum, counts) => sum + counts[bound], 0))
    const totalRange = invalidRows.length ? null
        : totals.size ? [Math.min(...totals), Math.max(...totals)] : sumBounds

    // Each other line has to keep its first roll, including lines not filled yet.
    const minimumByRow = countBounds.map(([minimum], index) => options[index].length ? minimum : 1)
    const additionLimits = rows.map((_, index) => {
        const others = minimumByRow.filter((minimum, i) => i !== index && minimum > 0)
        const reserved = Math.max(0, lineRange[1] - 1 - others.length)
        return maxTotal - others.reduce((sum, count) => sum + count, 0) - reserved
    })

    return {
        budgets, candidates, additionLimits, lineCount: active.length, lineRange, totalRange, conflict, invalidRows,
        valid: totals.size > 0 && !conflict,
    }
}

export function changeArtifactRoll(star, key, histories, tier, change, maxRolls) {
    const results = new Map()
    for (const history of histories) {
        const index = history.indexOf(tier)
        if (change < 0 && index < 0) continue
        if (change > 0 && history.length >= Math.min(maxRolls, maxLineRolls(star))) continue
        const updated = change > 0 ? [...history, tier].sort((a, b) => a - b)
            : history.filter((_, i) => i !== index)
        const value = artifactRollValue(star, key, updated)
        if (!results.has(value)) results.set(value, [])
        results.get(value).push(updated)
    }
    return Array.from(results, ([value, histories]) => ({ value, histories })).sort((a, b) => a.value - b.value)
}
