// Exercise the packaged phone layout in an empty Chrome profile, without network access.
import { createRequire } from 'node:module'
import { readFileSync, statSync } from 'node:fs'
import { resolve, sep } from 'node:path'
import assert from 'node:assert/strict'

const { chromium } = createRequire(import.meta.url)('playwright')
const base = resolve(process.argv[2] || 'dist')
const origin = 'https://localhost'
const browser = await chromium.launch({channel:'chrome', headless:true})
try {
    const page = await browser.newPage({
        viewport: {width:393, height:840}, isMobile:true, hasTouch:true,
        userAgent:'Mozilla/5.0 (Linux; Android 14; wv) AppleWebKit/537.36 Chrome/139.0.0.0 Mobile Safari/537.36',
    })
    await page.route('**/*', route => {
        const url = new URL(route.request().url())
        const file = resolve(base, url.pathname === '/' ? 'index.html' : decodeURIComponent(url.pathname.slice(1)))
        if (url.origin === origin && file.startsWith(base + sep) && statSync(file, {throwIfNoEntry:false})?.isFile()) {
            return route.fulfill({path:file})
        }
        return route.fulfill({status:404, body:'{}'})
    })
    const url = origin + '/#/team-optimization'
    const click = text => page.getByText(text, {exact:true}).last().click()
    await page.goto(url)
    await click('关闭统计')
    await click('以离线模式继续')
    await click('先自己逛逛')
    await page.goto(url)
    await page.locator('.team-configurations input[type=file]').setInputFiles({
        name:'example.json', mimeType:'application/json',
        buffer:readFileSync('examples/team-dps/skirk-vodyanitsa-20_5.mona-axis.json'),
    })
    await click('另存为新轴')
    const target = page.locator('.editor tbody tr').first().locator('button').filter({hasText:/动作|切换至/}).first()
    const metrics = () => ({
        width:innerWidth, editor:document.querySelector('.editor').clientWidth,
        title:document.querySelector('.toolbar h2').clientHeight, padding:getComputedStyle(document.body).paddingRight,
    })
    for (const width of [360,393,432]) {
        await page.setViewportSize({width, height:840})
        await target.scrollIntoViewIfNeeded()
        const before = await page.evaluate(metrics)
        await target.tap()
        const menu = page.locator('[data-slot="ui-select-menu"]')
        await menu.waitFor()
        const after = await page.evaluate(metrics)
        assert.equal(after.width, width)
        assert.deepEqual(after, before)
        assert(after.editor > width * .75 && after.title < 75)
        await page.keyboard.press('Escape')
        await menu.waitFor({state:'hidden'})
        const scroll = await page.locator('.action-timeline').evaluate(el => {
            el.scrollLeft = el.scrollWidth
            return el.scrollLeft
        })
        assert(scroll > 0)
        console.log(after)
    }
} finally {
    await browser.close()
}