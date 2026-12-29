import { computed } from 'vue'
import { POSITIONS } from '../algorithms/artifact-score/score.mjs'
import { nativeRequest } from './client.mjs'
import { createNativeMarks } from './marks.mjs'
import { latest, useNativeResult } from './use-result.mjs'

const marks = createNativeMarks(nativeRequest)

export function useMarksBuild(items, context) {
    return latest(signal => context.value ? marks.build(items.value, context.value, {signal}) : null,
        { artifacts: [], total: null, grade: '', count: 0 })
}

export function equippedMarksDetails(build, item, context, equipped) {
    return build.artifacts.find(row => row.pos === POSITIONS.indexOf(item.position)) || null
}

export function useMarksDetails(item, context, equipped) {
    return useNativeResult(signal => marks.details(item(), context.value, equipped(), {signal}))
}

export function useMarksRanking(item) {
    return useNativeResult(signal => marks.ranking(item(), {signal}))
}

export function useMarksInventory(items, context) {
    const unscored = () => items.value.map(item => ({ item, score: null, grade: undefined, error: undefined }))
    const sorted = latest(signal => context.value && items.value.length ? marks.inventory(items.value, context.value, {signal}) : null)
    return computed(() => sorted.value ?? unscored())
}
