// Requires the development server, Chrome and Playwright. Only the disposable browser profile is modified.
import test from 'node:test'
import assert from 'node:assert/strict'
import {createRequire} from 'node:module'

const {chromium} = createRequire(import.meta.url)('playwright')
const url = 'http://127.0.0.1:8080/#/calculate'
for (const viewport of [{width: 1440, height: 920}, {width: 390, height: 844}]) {
    test('添加月辉套装、切换月兆、保存并重开预设 ' + viewport.width, async t => {
        const browser = await chromium.launch({channel: 'chrome', headless: true})
        t.after(() => browser.close())
        const page = await browser.newPage({viewport})
        page.setDefaultTimeout(6500)
        const click = text => page.getByText(text, {exact: true}).first().click()
        await page.goto(url, {waitUntil: 'domcontentloaded'})
        await click('关闭统计')
        await click('以离线模式继续')
        await click('先自己逛逛')
        await page.goto(url)
        const open = () => page.locator('button.cond-row').filter({hasText: 'BUFF'}).click()
        const dialog = page.getByRole('dialog', {name: 'BUFF', exact: true})
        await open()
        await dialog.getByRole('button', {name: /添加 *BUFF/}).click()
        await page.locator('.buff-tab').filter({hasText: '圣遗物'}).click()
        for (const name of ['纺月的夜歌', '穹境示现之夜']) {
            await page.locator('.buff-choice').filter({hasText: name}).click()
        }
        await page.keyboard.press('Escape')
        await dialog.waitFor()
        assert.doesNotMatch(await dialog.innerText(), /不同月辉类型总增伤/)
        const control = dialog.locator('[aria-label="月兆状态"]')
        await control.getByText('自动').waitFor()
        for (const label of ['初辉', '无', '自动', '满辉']) {
            await control.click()
            await page.getByRole('option', {name: label, exact: true}).click()
            await control.getByText(label).waitFor()
        }
        assert.ok(await control.evaluate(e => e.getBoundingClientRect().right <= innerWidth))
        await page.keyboard.press('Escape')
        await page.locator('button.preset-save').click()
        const prompt = page.getByRole('dialog', {name: '新建自定义预设'})
        await prompt.locator('input').fill('moonlight-test')
        await prompt.getByRole('button', {name: '确定'}).click()
        await page.getByText(/保存.*moonlight-test/).first().waitFor()
        await page.goto(url + '?preset=moonlight-test')
        await page.reload()
        await open()
        await control.getByText('满辉').waitFor()
        await dialog.getByRole('switch', {name: /^停用纺月的夜歌/}).click()
        await dialog.getByRole('switch', {name: /^启用纺月的夜歌/}).click()
        await page.keyboard.press('Escape')
        await click('圣遗物设置')
        await page.locator('.artifact-settings-mode').getByText('手动', {exact: true}).click()
        for (const name of ['穹境示现之夜', '纺月的夜歌']) {
            const card = page.locator('article.item').filter({has: page.getByText(name, {exact: true})})
            await card.locator('[aria-label="月兆状态"]').waitFor()
            assert.equal(await card.getByText('月曜反应增伤', {exact: true}).count(), 0)
        }
    })
}
