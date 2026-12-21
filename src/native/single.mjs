import { nativeAnalysis } from './analysis.mjs'
import { nativeArtifact, nativeInfusion, nativeInput, panelTotals } from './input.mjs'
import { nativeRequest } from './client.mjs'

const message = error => '[' + error.stage + '] ' + error.field + ' ' + error.reason

export function createSingleCalculator(transport) {
    // Vue tracks reads until the first await. Capture nested talent, enemy and
    // affix settings before the host allocates an asynchronous IPC channel.
    const run = (job, options) => transport(JSON.parse(JSON.stringify(job)), options)
    return {
        async preview(input, skills, infusion, signal) {
            const result = await run({
                operation:'character_preview', input:nativeInput(input), skills,
                infusion:nativeInfusion(infusion),
            }, {signal})
            const hits = new Map()
            // Preserve request order for callers comparing several settings of one hit.
            const rows = result.analyses.map(item => item.error
                ? {value:null,error:message(item.error)}
                : {value:nativeAnalysis(item),error:''})
            rows.forEach((row, i) => hits.set(skills[i].index, row))
            return {hits, rows, attributes:result.attributes, transformative:result.transformative}
        },
        async analysis(input, infusion, signal) {
            return nativeAnalysis(await run({operation:'analysis', input:nativeInput(input),
                skill:input.skill, infusion:nativeInfusion(infusion)}, {signal}))
        },
        async builds(input, equipment, infusion, signal) {
            const rows = await run({
                operation: 'build_previews', input: nativeInput({ ...input, artifacts: [] }),
                skill: input.skill, infusion: nativeInfusion(infusion),
                builds: equipment.map(items => items.map(nativeArtifact)),
            }, {signal})
            return rows.map(row => row.error ? {error: message(row.error)} :
                {analysis: nativeAnalysis(row), attributes: row.attributes, recharge: row.recharge})
        },
        async targetScore(config, artifacts, signal) {
            const goal = config.target_function
            const {value} = await run({operation:'score', goal, input:nativeInput({...config,artifacts})}, {signal})
            return value
        },
        async panelBaseline(config, artifacts, signal) {
            return panelTotals(await run({operation:'panel', input:nativeInput({...config,artifacts})}, {signal}))
        },
    }
}

export const single = createSingleCalculator(nativeRequest)
