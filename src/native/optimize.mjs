import { nativeRequest } from './client.mjs'
import { nativeInput, panelTotals } from './input.mjs'
import { single } from './single.mjs'
import { PANEL_STATS } from '../../beta-data/panel-search.mjs'
import {
    invalidOptimizationResult, optimizationAbortError, optimizationErrorMessage, optimizationTrace,
} from './single-optimize-task.mjs'

const algorithms = new Map([['AStar', 'bounded'], ['Naive', 'exhaustive']])

export function selectedAlgorithm(name) {
    return name === 'AStarV2' ? 'AStar' : name
}

function damageSearch(config) {
    const algorithm = algorithms.get(selectedAlgorithm(config.algorithm)) ?? config.algorithm
    const { panel_max, ...constraint } = config.constraint
    const roster_bounds = {}
    for (const { key, minimum } of PANEL_STATS) {
        const min = constraint[minimum], max = panel_max?.[key]
        delete constraint[minimum]
        if (min || max != null) roster_bounds[key] = { ...(min && { min }), ...(max != null && { max }) }
    }
    // Rust decides from the compiled DSL whether missing slots are legal.
    return { goal: config.target_function, algorithm, limit: 100, allow_partial: !config.requireFullBuild, constraint, roster_bounds }
}

function panelSearch(config) {
    const { resultLimit, bounds, ...criteria } = config.panel_search
    return { goal: { kind: 'panel', ...criteria }, algorithm: 'bounded', limit: resultLimit,
        constraint: config.constraint, roster_bounds: bounds }
}

export async function nativeSingleOptimize(config, inventory, options) {
    return (await search(config, inventory, damageSearch(config), options)).results
}

export async function nativePanelOptimize(config, inventory, options) {
    return (await search(config, inventory, panelSearch(config), options)).results
}

// Candidate constraints never change the score of the gear already worn.
export async function optimizeWithBaseline(config, inventory, originalGear, { originalIds, reservedArtifactIds, ...options }) {
    const panel = config.panel_search
    const panelBaseline = panel ? await single.panelBaseline(config, originalGear, options.signal) : null
    const before = panel ? panelBaseline[panel.metric] : await single.targetScore(config, originalGear, options.signal)
    const objective = panel ? panelSearch(config) : damageSearch(config)
    const { results, originalInRange } = await search(config, inventory, objective, options, originalGear)
    // Snapshot scoring may use slot numbers. Reservations always use inventory IDs.
    const originalReserved = !!reservedArtifactIds && originalIds.some(id => id >= 0 && reservedArtifactIds.has(id))
    const keepOriginal = results.length > 0 && originalInRange && !originalReserved && (panel?.direction === 'asc'
        ? results[0].value > before
        : results[0].value < before)
    optimizationTrace(options.onDebug)({ phase: 'baseline-comparison', originalReserved, originalInRange, keepOriginal })
    return { results, panelBaseline, keepOriginal }
}

function pageRows(rows, panelMode) {
    const best = rows[0]?.value
    return rows.map(({ ids: [flower, feather, sand, goblet, head], value, panel }) => {
        const row = { flower, feather, sand, goblet, head, value }
        if (panelMode) return { ...row, panel: panelTotals(panel) }
        return { ...row, ratio: best > 0 ? value / best : null }
    })
}

function pageProgress(progress, elapsedMs, limit) {
    const { candidates, covered, evaluated, matched, complete } = progress
    const remainingGroups = candidates - covered
    // Pruned combinations advance coverage without evaluating a panel.
    const etaMs = elapsedMs >= 1000 && covered >= 3 ? elapsedMs * remainingGroups / covered : null
    return {
        phase: complete ? 'complete' : 'searching', searchStage: 'enumeration',
        candidateSpace: candidates, covered, evaluated, matched, remainingGroups,
        totalGroups: candidates, visitedGroups: covered, completedGroups: covered, stageRemainingGroups: remainingGroups, elapsedMs,
        prunedBySet: progress.pruned_by_set, prunedByStats: progress.pruned_by_stats, prunedByRank: progress.pruned_by_rank,
        matchedIsExact: complete ? progress.matched_is_exact : progress.pruned_by_rank === 0,
        retained: complete ? progress.rows.length : Math.min(limit, matched),
        percent: complete ? 100 : candidates ? covered / candidates * 100 : 0,
        etaScope: 'total', etaMs: complete ? 0 : etaMs,
    }
}

async function search(config, inventory, objective, { signal, onDebug, onProgress, ...options } = {}, originalGear = []) {
    const trace = optimizationTrace(onDebug)
    const started = performance.now()
    const panelMode = objective.goal?.kind === 'panel'
    const publish = progress => onProgress?.(pageProgress(progress, performance.now() - started, objective.limit))
    let settled = false
    try {
        if (signal?.aborted) throw optimizationAbortError()
        trace({ phase: panelMode ? 'panel-search-started' : 'optimization-started',
            candidateCount: inventory.length, algorithm: config.algorithm, nativeAlgorithm: objective.algorithm })
        if (panelMode) onProgress?.({ searchStage: 'panelCompile', candidateSpace: null, evaluated: 0,
            remainingGroups: null, percent: null, etaMs: null })
        const input = nativeInput({ ...config, artifacts: originalGear })
        const request = { operation: 'search', input, inventory, filter: config.filter, ...objective, verify: false, auto_threads: true }
        const report = await nativeRequest(request, {
            ...options, signal,
            onProgress(progress) {
                // A channel can finish before or after its IPC result. Publish the final count from the result.
                if (settled || signal?.aborted || progress.complete || progress.cancelled || progress.timed_out) return
                publish(progress)
            },
        })
        if (signal?.aborted || report?.cancelled) throw optimizationAbortError()
        // Preserve the Worker's distinction between a terminal results message and partial data.
        if (!report?.complete || !Array.isArray(report.rows)) {
            const field = report?.timed_out ? 'timed_out' : report?.complete ? 'rows' : 'complete'
            throw Object.assign(new Error('[search] ' + field + ' ' + invalidOptimizationResult),
                { stage: 'search', field, reason: invalidOptimizationResult })
        }
        const { rows, ...summary } = report
        const results = pageRows(rows, panelMode)
        publish(report)
        trace({ phase: 'optimization-finished', elapsedMs: performance.now() - started, resultCount: rows.length, summary })
        trace({ phase: 'completed', resultCount: results.length })
        return { results, originalInRange: report.original_in_range }
    } catch (error) {
        if (error.code === 'FEATURE_DISABLED') throw error
        if (error.name === 'AbortError') {
            const abort = optimizationAbortError()
            trace({ phase: 'cancelled', message: abort.message })
            throw abort
        }
        const { name, message, stack, stage, field, reason } = error
        const phase = stage === 'ipc' && field === 'platform' ? 'initialization' : 'optimization'
        trace({ phase: 'native-error', error: { phase, name, message, stack, stage, field, reason } })
        const failure = new Error(optimizationErrorMessage(phase, message), { cause: error })
        trace({ phase: 'failed', message: failure.message })
        throw Object.assign(failure, { stage, field, reason })
    } finally {
        settled = true
    }
}
