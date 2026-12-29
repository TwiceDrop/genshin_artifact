import {
    characterScoreProfiles, incompleteGrade, ScoreArtifactError, selectedScoreProfile, STAT_KEYS, toScoreArtifact, unsupportedScore
} from '../algorithms/artifact-score/score.mjs'

// Both transports preserve array order. The order of object keys is not a
// portable way to identify the visible substat rows.
const wire = a => ({ pos: a.pos, main: [a.mainKey, a.mainValue], subs: Object.entries(a.subs) })
// Capture the values and row order at submission. A player may edit the
// substats while the native host is calculating the mark for this revision.
const parts = (item, artifact) => {
    const keys = Object.keys(artifact.subs)
    const lines = item.normalTags.map(({name, value}) => [name, value, keys.indexOf(STAT_KEYS[name])])
    return row => lines.map(([name, value, index]) => ({ name, value, score: row.subs[index] }))
}

export function createNativeMarks(request) {
    const run = (query, options) => request({ operation: 'artifact_marks', query }, options)
    return {
        async build(items, context, options) {
            const present = items.filter(Boolean)
            const artifacts = present.map(toScoreArtifact)
            const selected = selectedScoreProfile(context, artifacts)
            if (!selected) return unsupportedScore(present.length)
            const { title, weights, profile } = selected
            const lines = present.map((item, i) => parts(item, artifacts[i]))
            const result = await run({ kind: 'build', profile, items: artifacts.map(wire) }, options)
            return { ...result, title: profile.rule ? result.title : title, weights, supported: true, grade: result.complete ? result.grade : incompleteGrade,
                artifacts: result.artifacts.map((row, i) => ({ ...row, subs: lines[i](row) })) }
        },
        async details(item, context, equipped = [], options) {
            if (!item) return null
            const a = toScoreArtifact(item)
            const full = equipped.filter(other => other && other.position !== item.position).map(toScoreArtifact).concat(a)
            const selected = selectedScoreProfile(context, full)
            if (!selected) return null
            const { title, weights, profile } = selected
            const lines = parts(item, a)
            const { title: resolvedTitle, artifacts: [row] } = await run({ kind: 'build', profile, items: [wire(a)] }, options)
            return { title: profile.rule ? resolvedTitle : title, weights, score: row.score, grade: row.grade, main: row.main, subs: lines(row) }
        },
        async ranking(item, options) {
            if (!item) return null
            const artifact = toScoreArtifact(item)
            return run({ kind: 'ranking', item: wire(artifact), groups: characterScoreProfiles(artifact) }, options)
        },
        async inventory(items, context, options) {
            // Rust applies the main-stat conditions to each item in this batch.
            const submitted = [], entries = [], invalid = []
            for (const item of items) {
                try {
                    const a = toScoreArtifact(item)
                    entries.push([wire(a), selectedScoreProfile(context, [a]).profile])
                    submitted.push(item)
                } catch (error) {
                    if (!(error instanceof ScoreArtifactError)) throw error
                    invalid.push({ item, score: null, grade: undefined, error: error.message })
                }
            }
            if (!entries.length) return invalid
            const rows = await run({ kind: 'inventory', entries }, options)
            return rows.map(({index, score, grade}) => ({ item: submitted[index], score, grade })).concat(invalid)
        },
    }
}
