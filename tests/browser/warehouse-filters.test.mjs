// Run against a local mainline build. MONA_TEST_DIST defaults to dist.
import assert from 'node:assert/strict'
import { statSync } from 'node:fs'
import { createRequire } from 'node:module'
import { resolve, sep } from 'node:path'
import test from 'node:test'

const { chromium } = createRequire(import.meta.url)('playwright')
const origin = 'https://localhost'
const base = resolve(process.env.MONA_TEST_DIST || 'dist')
const warehouse = origin + '/#/artifacts'

async function importAndRead(page, artifacts, message) {
    await page.locator('[data-tour="artifacts.more"]').tap()
    await page.getByRole('menuitem', { name: '导入' }).click()
    const dialog = page.getByRole('dialog', { name: '导入', exact: true })
    const file = { format: 'GOOD', version: 3, source: 'Synthetic', metadata: { uid: '100000001' }, artifacts }
    await dialog.locator('input[type=file]').setInputFiles({
        name: 'synthetic.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(file)),
    })
    await dialog.getByRole('button', { name: '确定' }).tap()
    await dialog.waitFor({ state: 'hidden' })
    const notice = page.locator('.art-notice').filter({ hasText: message })
    await notice.waitFor()
    // An accessibility node alone does not guarantee that any text can be seen.
    assert(await notice.evaluate(el => {
        const box = el.getBoundingClientRect()
        return box.top >= 0 && box.bottom <= innerHeight && box.height > 0 &&
            el.contains(document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2))
    }))
    await notice.getByRole('button', { name: '关闭' }).tap()
}

test('手机仓库导入回执、双暴和等级筛选、选中部位与套装主词条', async t => {
    const browser = await chromium.launch({ channel: 'chrome', headless: true })
    t.after(() => browser.close())
    const page = await browser.newPage({
        viewport: { width: 360, height: 800 }, hasTouch: true, isMobile: true, reducedMotion: 'reduce',
        userAgent: 'Mozilla/5.0 (Linux; Android 14; wv) AppleWebKit/537.36 Chrome/139.0.0.0 Mobile Safari/537.36',
    })
    page.setDefaultTimeout(10000)
    await page.route('**/*', route => {
        const url = new URL(route.request().url())
        const file = resolve(base, url.pathname === '/' ? 'index.html' : decodeURIComponent(url.pathname.slice(1)))
        if (url.origin === origin && file.startsWith(base + sep) && statSync(file, { throwIfNoEntry: false })?.isFile()) {
            return route.fulfill({ path: file })
        }
        return route.fulfill({ status: 404, body: '{}' })
    })
    await page.goto(warehouse)
    for (const text of ['关闭统计', '以离线模式继续', '先自己逛逛']) {
        await page.getByText(text, { exact: true }).last().click()
    }
    await page.goto(warehouse)
    const plume = {
        setKey: 'EmblemOfSeveredFate', slotKey: 'plume', mainStatKey: 'atk', rarity: 5, level: 16,
        substats: [{ key: 'critRate_', value: 7.8 }, { key: 'critDMG_', value: 15.5 },
            { key: 'atk_', value: 11.7 }, { key: 'hp', value: 299 }],
    }
    const bad = { ...plume, mainStatKey: 'hydro_dmg_' }
    await importAndRead(page, [bad], '部位或主词条无法识别')
    await importAndRead(page, [
        bad, plume, { ...plume, level: 15 },
        { ...plume, level: 17, substats: [{ key: 'def', value: 46 }, ...plume.substats.slice(1)] },
    ], '已导入 3 件圣遗物')
    const tabs = page.locator('.art-slots')
    await tabs.getByText('死之羽').tap()
    const cards = page.locator('.art-grid .art-card')
    await cards.nth(1).waitFor()
    assert.equal(await cards.count(), 2)
    await page.getByText('双暴副词条', { exact: true }).tap()
    assert.equal(await cards.count(), 1)
    assert.match(await cards.first().getAttribute('aria-label'), /\+16$/)
    await page.getByText('只显示16级以上', { exact: true }).tap()
    assert.equal(await cards.count(), 2)

    await page.evaluate(() => { document.documentElement.dataset.colorMode = 'dark' })
    const head = tabs.locator('button').filter({ hasText: '理之冠' })
    await head.tap()
    await head.hover()
    const contrast = await head.evaluate(el => {
        function luminance(rgb) {
            const [r, g, b] = rgb.match(/\d+/g).map(value => Number(value) / 255)
                .map(c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)
            return 0.2126 * r + 0.7152 * g + 0.0722 * b
        }
        const style = getComputedStyle(el)
        const bg = luminance(style.backgroundColor)
        return [...el.querySelectorAll('b, small')].map(label => {
            const fg = luminance(getComputedStyle(label).color)
            return (Math.max(bg, fg) + 0.05) / (Math.min(bg, fg) + 0.05)
        })
    })
    assert.equal(contrast.length, 2)
    assert(Math.min(...contrast) >= 4.5, String(contrast))
    await tabs.evaluate(el => { el.scrollLeft = 0 })
    await page.goto(origin + '/#/artifacts-kumi')
    await page.locator('.kumi-add').click()
    await page.getByRole('dialog').getByRole('textbox').fill('合成套装')
    await page.getByRole('dialog').getByRole('button', { name: '确定' }).click()
    const stat = page.locator('.shadcn-filters [aria-label="主词条"]')
    await page.getByRole('button', { name: '选择时之沙' }).click()
    await stat.click()
    await page.getByRole('option', { name: '元素充能效率' }).click()
    await page.locator('.ui-dialog-close').click()
    await page.getByRole('button', { name: '选择空之杯' }).click()
    await stat.getByText('任意', { exact: true }).waitFor()
    await stat.click()
    await page.getByRole('option', { name: '火元素伤害加成' }).waitFor()
    assert.equal(await page.getByRole('option', { name: '元素充能效率' }).count(), 0)
    await page.keyboard.press('Escape')
    await page.locator('.ui-dialog-close').click()
    await page.goto(warehouse)
    await head.waitFor()
    assert.equal(await head.getAttribute('aria-pressed'), 'true')
    assert(await head.evaluate(el => {
        const button = el.getBoundingClientRect(), bar = el.parentElement.getBoundingClientRect()
        return button.left >= bar.left && button.right <= bar.right
    }))
    await page.goto(origin + '/#/setup')
    await page.locator('#setup-locale').click()
    await page.getByRole('option', { name: 'English' }).click()
    await page.locator('#setup-locale').getByText('English').waitFor()
    await page.goto(warehouse)
    await page.getByText('Level 16 and above', { exact: true }).waitFor()
})
