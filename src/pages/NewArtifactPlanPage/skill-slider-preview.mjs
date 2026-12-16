// Limit the extra work to one selected hit. Large ranges use a moving window
// instead of sending hundreds of complete damage breakdowns to the UI.
const radius = 10
const isSlider = field => field.type === 'float' || field.type === 'int'

export function sliderPlan(fields, input, infusion, index) {
    const sliders = fields?.filter(isSlider)
    if (!sliders?.length) return null
    return { sliders, index, key: JSON.stringify([input, infusion, index]) }
}

export function createSkillPreview(calculator) {
    let previous
    return async (input, skills, infusion, signal, plan) => {
        if (!plan) {
            previous = null
            return calculator.preview(input, skills, infusion, signal)
        }
        const { key, index, sliders } = plan
        const name = input.character.name
        const config = skills[0].config
        const settings = config[name]
        const current = JSON.stringify(config)
        const byConfig = new Map()
        const extra = []
        for (const field of sliders) {
            const scale = field.type === 'float' ? 10 : 1
            const center = Math.round(settings[field.name] * scale)
            const start = Math.max(field.min * scale, center - radius)
            const end = Math.min(field.max * scale, center + radius)
            for (let i = start; i <= end; i++) {
                const variant = { [name]: { ...settings, [field.name]: i / scale } }
                const id = JSON.stringify(variant)
                if (id === current) continue
                const cached = previous?.key === key && previous.byConfig.get(id)
                if (cached) byConfig.set(id, cached)
                else extra.push({ index, config: variant })
            }
        }
        // Put the actual hits last so the index lookup still serves the live
        // configuration to analysis, scoring and the skill list.
        const result = await calculator.preview(input, [...extra, ...skills], infusion, signal)
        extra.forEach((skill, i) => byConfig.set(JSON.stringify(skill.config), result.rows[i]))
        byConfig.set(current, result.hits.get(index))
        const slider = { key, byConfig }
        if (!signal.aborted) previous = slider
        return { ...result, slider }
    }
}

export function sliderHit(preview, plan, config) {
    if (plan && preview?.slider?.key === plan.key) {
        return preview.slider.byConfig.get(JSON.stringify(config))
    }
}
