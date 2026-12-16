// Run with Playwright on the Node module path and Chrome installed.
import test from 'node:test'
import assert from 'node:assert/strict'
import path from 'node:path'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)
const { chromium } = require('playwright')
const { VueLoaderPlugin } = require('vue-loader')
const webpack = require('webpack')
const { fs } = require('memfs')
const script = source => 'data:text/javascript;charset=utf-8,' + encodeURIComponent(source)

// Keep the actual dialog, Radix controls, CSS and sort logic. Only the calculator and unrelated display data are synthetic.
async function comparisonBundle() {
    const entry = script(`
        import { createApp, h, ref } from 'vue'
        import Dialog from '@/pages/NewArtifactPlanPage/OptimizationResultsDialog.vue'
        const results = Array.from({ length: 8 }, (_, i) => ({ flower: i + 1, value: 100 - i }))
        const mona = {
            CalculatorInterface: { get_damage_analysis: () => ({ normal: { expectation: 110, critical: 220, non_critical: 100 } }) },
            CommonInterface: { get_attribute: ({ artifacts }) => ({ recharge: { base: artifacts[0] } }) },
        }
        const open = ref(true)
        window.events = []
        createApp({ render: () => h(Dialog, {
            modelValue: open.value, results, mona, input: { character: { name: 'Klee' } }, getArtifact: id => id, selectedIndex: 1,
            onSelect: id => window.events.push(id),
            'onUpdate:modelValue': value => { open.value = value; window.events.push(value) },
        }) }).mount('#app')
    `)
    const fixtures = {
        '@/utils/converter': 'export const convertArtifact = item => item',
        '@/i18n/i18n': 'export const useI18n = () => ({ ta: () => "Klee", t: () => "hit" })',
        '@/assets/_gen_character': 'export default { Klee: {} }',
    }
    const output = path.resolve('.cache/test/candidate-sort')
    const compiler = webpack({
        mode: 'development', devtool: false, entry, output: { path: output, filename: 'dialog.js', publicPath: '' },
        resolve: { extensions: ['.ts', '.js', '.vue'], alias: {
            '@/components/display/ArtifactDisplay.vue': false, './DamagePanel.vue': false, '@': path.resolve('src'),
        } },
        module: { rules: [
            { test: /\.vue$/, loader: 'vue-loader' },
            { test: /\.ts$/, loader: 'ts-loader', options: { transpileOnly: true, appendTsSuffixTo: [/\.vue$/] } },
            { test: /\.css$/, use: ['vue-style-loader', 'css-loader'] },
        ] },
        plugins: [new VueLoaderPlugin(), new webpack.NormalModuleReplacementPlugin(/^@\//, resource => {
            if (fixtures[resource.request]) resource.request = script(fixtures[resource.request])
        })],
    })
    compiler.outputFileSystem = fs
    const stats = await new Promise((resolve, reject) => compiler.run((error, result) => error ? reject(error) : resolve(result)))
    assert.equal(stats.hasErrors(), false, stats.toString({ all: false, errors: true }))
    return fs.readFileSync(path.join(output, 'dialog.js'), 'utf8')
}

test('触屏选择充能效率只排序，主动点候选行才换装并关闭比较窗口', async t => {
    const content = await comparisonBundle()
    const browser = await chromium.launch({ channel: 'chrome', headless: true })
    t.after(() => browser.close())
    for (const [width, height] of [[375, 812], [412, 915]]) {
        const page = await browser.newPage({ viewport: { width, height }, hasTouch: true, isMobile: true })
        page.setDefaultTimeout(4000)
        await page.setContent('<meta name="viewport" content="width=device-width,initial-scale=1"><div id="app"></div>')
        await page.addScriptTag({ content })
        const sort = page.locator('[aria-label="候选排序指标"]')
        const first = page.locator('.build-result').first()
        await sort.tap()
        await page.getByRole('option', { name: '充能效率' }).tap()
        await page.waitForFunction(() => document.querySelector('[role=option]') === null)
        assert.deepEqual(await page.evaluate(() => window.events), [], String(width))
        assert.match(await sort.innerText(), /充能效率/)
        assert.equal(await first.getAttribute('data-result-index'), '8')
        await first.locator('.objective').tap()
        assert.deepEqual(await page.evaluate(() => window.events), [8, false])
        await page.close()
    }
})
