import { computed } from 'vue'
import {
    getMarkClass, scoreBuild, scoreDetails, scoreRanking, POSITIONS
} from '../algorithms/artifact-score/score.mjs'
import { nativeEnabled, nativeRequest } from './client.mjs'
import { createNativeMarks } from './marks.mjs'
import { latest } from './use-result.mjs'

const marks = createNativeMarks(nativeRequest)

export function useMarksBuild(items, context) {
    if (!nativeEnabled()) return computed(() => context.value ? scoreBuild(items.value, context.value) : null)
    return latest(signal => context.value ? marks.build(items.value, context.value, {signal}) : null,
        { artifacts: [], total: null, grade: '', count: 0 })
}

export function equippedMarksDetails(build, item, context, equipped) {
    if (!nativeEnabled()) return scoreDetails(item, context, equipped)
    return build.artifacts.find(row => row.pos === POSITIONS.indexOf(item.position)) || null
}

export function useMarksDetails(item, context, equipped) {
    if (!nativeEnabled()) return computed(() => scoreDetails(item(), context.value, equipped()))
    return latest(signal => marks.details(item(), context.value, equipped(), {signal}))
}

export function useMarksRanking(item) {
    if (nativeEnabled()) return latest(signal => marks.ranking(item(), {signal}))
    return computed(() => {
        const ranking = scoreRanking(item())
        return { ...ranking, grade: getMarkClass(ranking.score),
            characters: ranking.characters.map(row => ({ ...row, grade: getMarkClass(row.score) })) }
    })
}

export function useMarksInventory(items, context) {
    const unscored = () => items.value.map(item => ({ item, score: null, grade: undefined }))
    if (!nativeEnabled()) return computed(() => {
        if (!context.value) return unscored()
        return items.value.map(item => {
            const score = scoreBuild([item], context.value).artifacts[0].score
            return { item, score, grade: getMarkClass(score) }
        }).sort((a, b) => b.score - a.score)
    })
    const sorted = latest(signal => context.value && items.value.length ? marks.inventory(items.value, context.value, {signal}) : null)
    return computed(() => sorted.value ?? unscored())
}
