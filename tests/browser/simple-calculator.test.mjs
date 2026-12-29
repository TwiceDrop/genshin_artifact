// Run with a mainline MONA_TEST_DIST and a KUUTAR_NATIVE_BIN built from this checkout.
import test from 'node:test'
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { statSync } from 'node:fs'
import { resolve, sep } from 'node:path'
import { nativeBatch } from '../../beta-tools/native-stream.mjs'

const origin = 'https://localhost'
const site = resolve(process.env.MONA_TEST_DIST || 'dist')
const binary = process.env.KUUTAR_NATIVE_BIN

function inventory() {
    const data = {format:'GOOD', version:3, source:'Synthetic', metadata:{uid:'100000001'},
        characters:[], weapons:[], artifacts:[]}
    for (const [key, weapon, setKey] of [
        ['HuTao', 'WhiteTassel', 'GladiatorsFinale'],
        ['Sucrose', 'SacrificialFragments', 'ViridescentVenerer'],
        ['Xingqiu', 'SacrificialSword', 'EmblemOfSeveredFate'],
    ]) {
        data.characters.push({key, level:90, ascension:6, constellation:0, talent:{auto:9, skill:9, burst:9}})
        data.weapons.push({key:weapon, level:90, ascension:6, refinement:1, location:key})
        for (const [index, slotKey] of ['flower', 'plume', 'sands', 'goblet', 'circlet'].entries()) {
            data.artifacts.push({slotKey, setKey, rarity:5, level:20, location:key, lock:false,
                mainStatKey:['hp', 'atk', 'hp_', 'pyro_dmg_', 'critDMG_'][index],
                substats:[{key:'critRate_', value:3.9}, {key:'eleMas', value:23},
                    {key:'def', value:23}, {key:'enerRech_', value:6.5}]})
        }
    }
    for (const value of [15.6, 11.7]) {
        data.artifacts.push({...data.artifacts[0], location:'', substats:[
            {key:'critRate_', value}, {key:'critDMG_', value:15.5}, {key:'def', value:23}, {key:'enerRech_', value:6.5},
        ]})
    }
    return data
}

async function openCalculator(browser, width, sample = inventory()) {
    const page = await browser.newPage({viewport:{width, height:width === 360 ? 780 : 960},
        isMobile:width === 360, hasTouch:width === 360, reducedMotion:'reduce', serviceWorkers:'block'})
    page.setDefaultTimeout(8000)
    await page.route('**/*', route => {
        const url = new URL(route.request().url())
        const file = resolve(site, '.' + (url.pathname === '/' ? '/index.html' : decodeURIComponent(url.pathname)))
        if (url.origin !== origin || !file.startsWith(site + sep) || !statSync(file, {throwIfNoEntry:false})?.isFile()) {
            return route.fulfill({status:404, body:'{}'})
        }
        return route.fulfill({path:file})
    })
    await page.exposeFunction('runLocal', (name, args) => {
        if (name === 'kuutar_devices') return {cpu:true, gpu:[]}
        if (name === 'kuutar_cancel') return {found:false}
        assert.equal(name, 'kuutar_calculate')
        return nativeBatch(binary, [args.request])[0]
    })
    await page.addInitScript(() => {
        window.isTauri = true
        let counter = 0
        window.__TAURI_INTERNALS__ = {
            transformCallback:() => ++counter, unregisterCallback() {},
            async invoke(name, args) {
                const result = await window.runLocal(name, args)
                if (result.error) throw result.error
                return result
            },
        }
    })
    await page.goto(origin + '/#/uid-data')
    for (const text of ['关闭统计', '以离线模式继续', '先自己逛逛']) {
        await page.getByText(text, {exact:true}).last().click()
    }
    await page.goto(origin + '/#/uid-data')
    await page.locator('.mys-import input[type=file][accept*="json"]').setInputFiles({
        name:'synthetic.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(sample)),
    })
    await page.locator('.roster-avatar').nth(2).waitFor()
    await page.goto(origin + '/#/calculate')
    return page
}

test('简化模式的最优与指定候选按实际五件带入，重载后可恢复原专业模拟与锁定状态', {skip:!binary}, async t => {
    const { chromium } = createRequire(import.meta.url)('playwright')
    const browser = await chromium.launch({channel:'chrome', headless:true})
    t.after(() => browser.close())
    for (const width of [1360, 360]) await t.test(String(width), async t => {
        const page = await openCalculator(browser, width)
        t.after(() => page.close())
        const errors = []
        page.on('pageerror', error => errors.push(error.message))
        const click = (text, area = page) => area.getByText(text, {exact:true}).last().click()
        const member = i => page.locator('.simple-calculator .member').nth(i)
        const metrics = page.locator('.simple-calculator .metrics')
        const run = async () => {
            await page.locator('.simple-calculator .run').click()
            await page.getByRole('button', {name:'比较候选', exact:true}).waitFor()
        }
        await click('选择角色预设')
        await page.getByRole('button', {name:/选择行秋/}).click()
        await click('否，使用角色预设')
        await click('同词条替换')
        await page.locator('.all-slots [role=combobox]').click()
        await page.getByRole('option', {name:'翠绿之影'}).click()
        await click('应用模拟')
        await page.getByText('还原套装', {exact:true}).waitFor()
        await click('简化')
        for (const [i, name] of ['胡桃', '砂糖', '行秋'].entries()) {
            await member(i).locator('.identity').click()
            await click(name, page.locator('.character-options'))
        }
        await click('跳过预设', member(0))
        await member(0).locator('.set-trigger').click()
        await click('角斗士的终幕礼', page.locator('.set-grid'))
        await run()
        await click('修改面板')
        await page.locator('.answer-field input').first().fill('800')
        await run()
        assert.match(await metrics.innerText(), /26,572\.64/)
        if (width === 1360) {
            await page.goto(origin + '/#/artifacts')
            await click('生之花', page.locator('.art-slots'))
            await page.locator('.art-card').filter({hasText:'15.6%'}).first().click()
            const lock = page.locator('.art-detail-lock-action')
            await lock.click()
            await lock.filter({hasText:'解锁'}).waitFor()
            await page.locator('.ui-dialog-close').last().click()
            await page.goto(origin + '/#/calculate')
            await click('简化')
            await member(0).waitFor()
            assert.equal(await metrics.count(), 0)
            await run()
        }
        else {
            await click('比较候选')
            await page.getByRole('button', {name:'切换到第 2 套'}).click()
        }
        // The second build on mobile becomes the desktop best after the first flower is locked.
        assert.match(await metrics.innerText(), /25,698\.13/)
        await click('带入专业模式')
        const equipment = page.locator('.hero-equipment')
        const flower = equipment.locator('.artifact-item-or-button[data-slot="0"]')
        await flower.getByText('11.7%', {exact:true}).waitFor()
        await page.getByText('恢复专业模式草稿', {exact:true}).waitFor()
        await page.waitForTimeout(500) // Allow the single-calculation draft debounce to commit.
        await page.reload()
        await click('恢复进度')
        await flower.getByText('11.7%', {exact:true}).waitFor()
        await click('恢复专业模式草稿')
        await page.getByText('还原套装', {exact:true}).waitFor()
        assert.match(await equipment.innerText(), /野花记忆的绿野/)
        assert.deepEqual(errors, [])
    })
    await t.test('流浪乐章带入后显示与选中配装一致的三档平均', async t => {
        const sample = inventory()
        sample.weapons.find(w => w.location === 'Sucrose').key = 'TheWidsith'
        const page = await openCalculator(browser, 1360, sample)
        t.after(() => page.close())
        await page.getByText('简化', {exact:true}).click()
        await page.locator('.simple-calculator .member .identity').first().click()
        await page.locator('.character-options').getByText('砂糖', {exact:true}).click()
        await page.locator('.simple-calculator .run').click()
        await page.getByRole('button', {name:'比较候选', exact:true}).waitFor()
        const best = await page.locator('.simple-calculator .metrics .best').innerText()
        await page.getByRole('button', {name:'带入专业模式'}).click()
        const output = page.locator('.calc-top-bar .dsl-damage output')
        await output.getByText('简化模式期望（3 档平均）', {exact:true}).waitFor()
        assert.equal(await output.locator('strong').innerText(), best)
    })
})
