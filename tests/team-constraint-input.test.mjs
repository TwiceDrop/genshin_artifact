import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { compile } from 'vue'

test('team constraint inputs round-trip percentages without floating-point tails', () => {
    const page = readFileSync(new URL('../src/pages/TeamOptimizationPage/TeamDpsPage.vue', import.meta.url), 'utf8')
    const [input] = page.match(/<TeamNumberInput\b[^>]*constraint\[field\][^>]*\/>/)
    const render = compile(input, { isCustomElement: () => true })
    const constraint = {}
    for (const [field, factor, value] of [
        ['minRecharge', 100, 111],
        ['minCritical', 100, 29],
        ['minCriticalDamage', 100, 112.345],
        ['minElementalMastery', 1, 123.45],
    ]) {
        const props = () => render({ members: [{ constraint }], settingsRole: 0, field, factor, title: field }, []).props
        props()['onUpdate:modelValue'](value)
        assert.equal(constraint[field], value / factor)
        assert.equal(props()['model-value'], value)
    }
})
