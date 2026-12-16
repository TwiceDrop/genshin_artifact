// Smoke-test the actual Vue production bundles. The browser starts with an
// empty private profile. All HTTP, file imports and IPC responses are local.
import { createRequire } from 'node:module'
import { existsSync } from 'node:fs'
import { resolve, sep } from 'node:path'
import assert from 'node:assert/strict'
import { nativeBatch } from '../native-stream.mjs'

const { chromium } = createRequire(import.meta.url)('playwright')
const [cli, native, legacy] = process.argv.slice(2)
assert.ok(cli && native && legacy, 'Pass kuutar_core, native dist and original dist')
const origin = 'http://127.0.0.1:47504'
const calculator = origin + '/#/calculate'
const snapshot = 'kuutar-lab-test'
const source = 'prop x = Amber.atk\nresult = x'
const document = { name: '合成手法', character: 'Amber', source, generator: null, weapon: null }
const sample = {
    format: 'GOOD', version: 3, source: 'Synthetic',
    artifacts: ['flower', 'plume', 'sands', 'goblet', 'circlet', 'sands'].map((slotKey, i) => ({
        slotKey, level: 20, rarity: 5, location: '', setKey: 'GladiatorsFinale', lock: false,
        mainStatKey: ['hp', 'atk', 'atk_', 'pyro_dmg_', 'critDMG_', 'hp_'][i],
        substats: [
            { key: 'eleMas', value: 140 }, { key: 'critRate_', value: 3.9 },
            { key: 'def', value: 23 }, { key: 'enerRech_', value: 6.5 },
        ],
    })),
}
const file = (name, data) => ({ name, mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(data)) })
const errors = [], calls = [], failed = [], workers = [], wasm = []
const browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--disable-background-networking'] })
const context = await browser.newContext({
    viewport: { width: 1440, height: 920 }, serviceWorkers: 'block', acceptDownloads: true,
})
context.setDefaultTimeout(12000)

async function open(directory, nativeMode, route) {
    const dist = resolve(directory)
    const page = await context.newPage()
    page.on('pageerror', e => errors.push(e.message))
    page.on('console', m => {
        if (m.type() === 'error' && !m.text().startsWith('Failed to load resource')) errors.push(m.text().slice(0, 500))
    })
    page.on('worker', worker => { if (nativeMode) workers.push(worker.url()) })
    await page.route('**/*', request => {
        const u = new URL(request.request().url())
        if (u.origin !== origin) return request.abort()
        if (u.pathname.startsWith('/api/')) {
            const data = u.pathname === '/api/calculation/session' ? { id: 'synthetic-session' } : { loggedIn: false, enabled: false }
            return request.fulfill({ json: data })
        }
        const path = resolve(dist, '.' + (u.pathname === '/' ? '/index.html' : decodeURIComponent(u.pathname)))
        if (!path.startsWith(dist + sep) || !existsSync(path)) return request.fulfill({ status: 404, body: '' })
        if (path.endsWith('.wasm')) {
            wasm.push({ nativeMode, file: u.pathname })
            if (nativeMode) return request.abort()
        }
        return request.fulfill({ path })
    })
    await page.exposeFunction('invokeLocal', (name, { request }) => {
        assert.ok(nativeMode, 'the original build must not call the new transport')
        if (name === 'kuutar_cancel') return true
        if (name === 'kuutar_devices') return []
        assert.equal(name, 'kuutar_calculate')
        const [result] = nativeBatch(cli, [request])
        calls.push(request.operation)
        if (result.error) failed.push([request.operation, result.error])
        return result
    })
    await page.addInitScript(isNative => {
        localStorage.setItem('mona.automaticReleaseUpdates', 'false')
        if (isNative) Object.defineProperty(window, 'WebAssembly', { value: undefined })
        window.isTauri = true
        let count = 0
        window.__TAURI_INTERNALS__ = {
            transformCallback: () => ++count, unregisterCallback: () => {},
            async invoke(name, args) {
                const result = await window.invokeLocal(name, args)
                if (result.error) throw result.error
                return result
            },
        }
    }, nativeMode)
    await page.goto(route, { waitUntil: 'domcontentloaded' })
    return page
}

// Inspect the exact export Blob without saving files in the user's downloads.
async function download(page, selector) {
    await page.evaluate(() => {
        window.syntheticExport = new Promise((resolve, reject) => {
            function capture(event) {
                const a = event.target.closest('a[download]')
                if (!a) return
                event.preventDefault()
                document.removeEventListener('click', capture, true)
                fetch(a.href).then(response => response.json()).then(resolve, reject)
            }
            document.addEventListener('click', capture, true)
        })
    })
    await selector.click()
    return page.evaluate(() => Promise.race([
        window.syntheticExport,
        new Promise((_, reject) => setTimeout(() => reject(Error('No export link')), 8000)),
    ]))
}

async function closeDialog(page) {
    const active = page.getByRole('dialog').last()
    const title = await active.locator('header .ui-dialog-title').innerText()
    await active.locator('button.ui-dialog-close').click()
    await page.getByRole('dialog', { name: title, exact: true }).waitFor({ state: 'hidden' })
}

async function exercise(page) {
    const click = text => page.getByText(text, { exact: true }).first().click()
    const close = () => closeDialog(page)
    for (const text of ['关闭统计', '以离线模式继续', '先自己逛逛']) await click(text)
    await page.goto(origin + '/#/artifacts')
    await click('导入')
    const dialog = page.getByRole('dialog', { name: '导入', exact: true })
    await dialog.locator('input[type=file]').setInputFiles(file('GOOD.json', sample))
    await dialog.getByRole('button', { name: '确定' }).click()
    await page.locator('[role=dialog] input:visible').last().fill('100000001')
    await page.getByText('确定', { exact: true }).last().click()
    await page.locator('button.art-card').first().waitFor()
    await page.goto(calculator)
    await page.locator('button.calc-top-run').click()
    await click('查看搭配')
    await page.locator('.build-result').first().waitFor()
    assert.equal(await page.locator('.build-result').count(), 2)
    await click('详情')
    assert.match(await page.locator('.result-stats').innerText(), /攻击力 1878\.3/)
    await page.locator('.build-result').last().click()
    await click('新评分')
    await click('计算当前圣遗物新评分')
    await page.getByText('评分依据', { exact: true }).first().waitFor()
    await page.locator('button.dmg-link').click()
    assert.match(await page.locator('.native-detail').innerText(), /920\.5557/)
    await close()
    await page.locator('.hero-stats-more').click()
    await click('词条收益曲线')
    await page.getByRole('dialog', { name: '词条收益曲线' }).locator('canvas').first().waitFor()
    await close()
    await click('最优收益曲线 · 0～20 条')
    await page.getByText('计算完成 · 0～20 条均已完整枚举', { exact: true }).first().waitFor({ timeout: 30000 })
    await close()
    await close()
    await page.locator('.calc-top-target').click()
    await click('面板配装')
    await close()
    await page.locator('.calc-top-run').click()
    await click('查看搭配')
    assert.match(await page.locator('.panel-baseline').innerText(), /1491\.0/)
    assert.equal(await page.locator('.panel-row-actions').count(), 2)
    await page.locator('.panel-row-actions').first().getByText('应用').click()
    await page.locator('.calc-top-target').click()
    await click('伤害配装')
    await click('kuutar_dsl')
    await page.getByRole('dialog').locator('textarea:visible').first().fill(source)
    await close()
    await page.locator('.calc-top-run').click()
    await click('查看搭配')
    await page.locator('.build-result').first().waitFor()
    const scores = await page.locator('.build-result .objective').allInnerTexts()
    assert.deepEqual(scores.map(text => text.split('\n')[0]), ['1,878.27', '1,491.02'])
    await close()
    await page.locator('button.preset-save').click()
    const prompt = page.getByRole('dialog', { name: '新建自定义预设' })
    await prompt.locator('input').fill(snapshot)
    await prompt.getByRole('button', { name: '确定' }).click()
    await page.locator('button.preset-save', { hasText: snapshot }).waitFor()
    const gear = await download(page, page.locator('button.export-artifact-loadout'))
    assert.equal(gear.characters[0].artifacts.length, 5)
    await page.locator('.calc-top-target').click()
    await click('kuutar_dsl 生成器')
    await page.locator('.skill-list .skill-add:enabled').first().waitFor()
    assert.equal(await page.locator('.skill-error').count(), 0)
    await close()
    await page.goto(origin + '/#/dsl-management')
    await page.locator('[data-dsl-add]:enabled').waitFor()
    await page.locator('.dsl-file-input').setInputFiles(file('test.mona-dsl.json', {
        version: 1, format: 'mona-dsl-entry', document,
    }))
    const out = await download(page, page.getByRole('button', { name: '导出 ' + document.name }))
    assert.equal(out.document.source, source)
    return gear
}

try {
    const page = await open(native, true, calculator)
    const gear = await exercise(page)
    const saved = await context.storageState({ indexedDB: true })
    assert.ok(JSON.stringify(saved.origins[0].indexedDB).includes(snapshot))
    await page.close()
    const preset = calculator + '?preset=' + snapshot
    for (const mode of [false, true]) {
        const restored = await open(mode ? native : legacy, mode, preset)
        await restored.locator('button.preset-save', { hasText: snapshot }).waitFor()
        await restored.locator('.feature-number', { hasText: '859' }).waitFor()
        assert.deepEqual(await download(restored, restored.locator('button.export-artifact-loadout')), gear)
        await restored.locator('.calc-top-target').click()
        assert.equal(await restored.getByRole('dialog').locator('textarea:visible').first().inputValue(), source)
        await restored.close()
    }
    const operations = [...new Set(calls)].sort()
    for (const op of ['character_preview', 'artifact_marks', 'support', 'roster', 'analysis', 'search', 'build_previews',
        'score', 'panel', 'dynamic_score', 'bonus_per_stat', 'curve', 'validate_dsl']) assert.ok(operations.includes(op), op)
    assert.equal(calls.filter(op => op === 'search').length, 3)
    assert.deepEqual(wasm.filter(row => row.nativeMode), [])
    assert.ok(wasm.length > 0)
    assert.deepEqual(failed, [])
    assert.deepEqual(errors, [])
    console.log({ operations, nativeWorkers: workers.length, nativeWasmRequests: 0, originalWasmRequests: wasm.length, restored: 2 })
} catch (error) {
    for (const page of context.pages()) console.error(page.url(), (await page.locator('body').innerText()).slice(-480))
    console.error({ failed, errors, operations: [...new Set(calls)] })
    throw error
} finally {
    await browser.close()
}
