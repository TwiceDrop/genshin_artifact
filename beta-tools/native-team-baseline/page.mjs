// Offline check of the packaged team page. Each run gets an empty browser
// context. The desktop IPC boundary is the only substitute for the native host.
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { resolve, sep } from 'node:path'
import { nativeBatch } from '../native-stream.mjs'

const { chromium } = createRequire(import.meta.url)('playwright')
const [, , output, binary] = process.argv
assert.ok(output && binary, 'Usage: node beta-tools/native-team-baseline/page.mjs DIST KUUTAR_CLI')
const dist = resolve(output)
assert.ok(existsSync(resolve(dist, 'index.html')) && existsSync(binary))
const origin = 'http://127.0.0.1:47504'
const axis = JSON.parse(readFileSync(new URL('../../examples/team-dps/zibai-lunar-crystallize.json', import.meta.url)))
const previousAxis = JSON.parse(readFileSync(new URL('../../examples/team-dps/skirk-vodyanitsa-20_5.mona-axis.json', import.meta.url)))
const upload = (name, data) => ({name, mimeType:'application/json', buffer:Buffer.from(JSON.stringify(data))})

function inventory() {
    const slots = ['flower', 'plume', 'sands', 'goblet', 'circlet']
    const main = ['hp', 'atk', 'def_', 'geo_dmg_', 'critDMG_']
    return {format:'GOOD', version:3, source:'Synthetic', artifacts:Array.from({length:20}, (_, i) => ({
        slotKey:slots[i % 5], level:20, rarity:5, location:'', setKey:'GladiatorsFinale', lock:false,
        mainStatKey:main[i % 5], substats:[{key:'eleMas', value:19 * (1 + Math.floor(i / 5))},
            {key:'critRate_', value:3.9}, {key:'def', value:23}, {key:'enerRech_', value:6.5}],
    }))}
}

async function session(browser, mode) {
    const control = mode === 'events-control'
    const eventAxis = mode.startsWith('events')
    const originalAxis = mode === 'events-short'
        ? {...previousAxis, timeline:previousAxis.timeline.filter(row => ['switch', 'cast'].includes(row.kind) || row.id === 'event-15')}
        : previousAxis
    const legacy = mode === 'actions' || eventAxis && mode !== 'events'
    const table = mode === 'table'
    const screen = table ? {
        viewport:{width:390, height:844},
        userAgent:'Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Mobile Safari/537.36',
    } : {viewport:{width:1440, height:920}}
    const context = await browser.newContext({...screen, serviceWorkers:'block'})
    const page = await context.newPage()
    const errors = [], calls = [], workers = [], wasm = [], external = []
    page.on('crash', () => errors.push('Browser renderer crashed'))
    page.on('pageerror', error => errors.push(error.message))
    page.on('worker', worker => workers.push(worker.url()))
    page.on('console', message => {
        if (message.type() === 'error' && !message.text().startsWith('Failed to load resource')) errors.push(message.text().slice(0, 300))
    })
    await context.route('**/*', route => {
        const url = new URL(route.request().url())
        if (url.origin !== origin) {
            external.push(url.origin)
            return route.abort()
        }
        if (url.pathname.startsWith('/api/')) return route.fulfill({json:url.pathname === '/api/calculation/session'
            ? {id:'synthetic-session'} : {loggedIn:false, enabled:false}})
        const path = resolve(dist, '.' + (url.pathname === '/' ? '/index.html' : decodeURIComponent(url.pathname)))
        if (path.endsWith('.wasm')) {
            wasm.push(url.pathname)
            if (!legacy) return route.abort()
        }
        if (!path.startsWith(dist + sep) || !existsSync(path)) return route.fulfill({status:404, body:''})
        return route.fulfill({path})
    })
    await page.exposeFunction('invokeLocal', (name, args) => {
        if (name === 'kuutar_cancel') return true
        if (name === 'kuutar_devices') return {gpu:[]}
        assert.equal(name, 'kuutar_calculate')
        const [result] = nativeBatch(binary, [args.request])
        calls.push({operation:args.request.operation, request:args.request, result, backend:args.backend})
        if (result.error) errors.push(result.error)
        return result
    })
    await page.addInitScript(allowWasm => {
        localStorage.setItem('mona.automaticReleaseUpdates', 'false')
        if (!allowWasm) Object.defineProperty(window, 'WebAssembly', {value:undefined})
        window.isTauri = true
        let count = 0
        window.__TAURI_INTERNALS__ = {
            transformCallback:() => ++count, unregisterCallback:() => {},
            async invoke(name, args) {
                const result = await window.invokeLocal(name, args)
                if (result.error) throw result.error
                return result
            },
        }
    }, legacy)
    page.setDefaultTimeout(mode === 'events-full' ? 90000 : 10000)
    const click = name => page.getByText(name, {exact:true}).first().click()
    const button = name => page.getByRole('button', {name, exact:true}).first()
    const select = async (label, value) => {
        await page.getByRole('combobox', {name:label, exact:true}).press('Enter')
        await page.getByRole('option', {name:value, exact:true}).press('Enter')
    }
    const rendered = async () => Number((await page.locator('.metric-total strong').textContent()).replaceAll(',', ''))
    const current = () => calls.findLast(c => c.operation === 'team_result')
    const teamCalls = () => calls.filter(c => ['rotation','team_preview','team_result','joint'].includes(c.operation))
    const debug = async () => console.log({
        body:(await page.locator('body').innerText({timeout:2000}).catch(e => e.message)).replace(/\s+/g,' ').slice(-620),
        operations:calls.map(c=>c.operation), errors, workers, wasm, external:[...new Set(external)],
    })
    try {
        await page.goto(origin + '/#/artifacts', {waitUntil:'domcontentloaded'})
        for (const label of ['关闭统计', '以离线模式继续', '先自己逛逛']) await click(label)
        if (!table) {
            await page.goto(origin + '/#/artifacts')
            await click('导入')
            const dialog = page.getByRole('dialog', {name:'导入', exact:true})
            await dialog.locator('input[type=file]').setInputFiles(upload('GOOD.json', inventory()))
            await dialog.getByRole('button', {name:'确定'}).click()
            await page.locator('[role=dialog] input:not([type=file]):visible').last().fill('100000001')
            await page.getByText('确定', {exact:true}).last().click()
            await page.locator('button.art-card').first().waitFor()
        }
        await page.goto(origin + '/#/team-optimization')
        if (table) {
            await button('新建动作轴').click()
            const members = page.locator('.member-picker')
            for (const name of ['哥伦比娅','兹白','莉奈娅','叶洛亚']) await members.getByText(name,{exact:true}).click()
            await button('创建动作轴').click()
            await button('添加动作').click()
            const tableRows = page.locator('table[aria-label="动作时间轴"] tbody tr')
            const time = row => row.locator('input[aria-label="时间（秒）"]')
            await time(tableRows.first()).fill('1.5')
            await time(tableRows.first()).press('Tab')
            await button('反应').click()
            await click('蒸发')
            await button('完成').click()
            await button('复制').click()
            assert.equal(await tableRows.count(),2)
            await time(tableRows.nth(1)).fill('2.1')
            await time(tableRows.nth(1)).press('Tab')
            await tableRows.nth(1).getByRole('button',{name:'反应'}).click()
            await page.locator('.reaction-segment').first().waitFor()
            const copied = calls.findLast(c=>c.operation==='rotation')
            assert.equal(copied.request.rotation.selections.length,2)
            await button('取消').click()
            await tableRows.first().getByRole('button',{name:'删除'}).click()
            await button('用于计算').click()
            await button('计算当前配装').click()
            await page.locator('.dps-events').waitFor()
            const rotation = current().request.team.rotation
            assert.equal(rotation.axis.timeline.length,1)
            assert.equal(rotation.axis.timeline[0].id,'action-2')
            assert.equal(rotation.axis.timeline[0].timeMs,2100)
            assert.equal(rotation.selections.length,1)
            assert.equal(rotation.selections[0].action,'action-2')
            assert.deepEqual(rotation.selections[0].reactions,['Vaporize'])
            assert.deepEqual(errors,[])
            assert.deepEqual(workers,[])
            assert.deepEqual(wasm,[])
            console.log(mode,await rendered())
            return
        }
        await page.locator('[data-axis-import]').first().click()
        const chooser = page.waitForEvent('filechooser')
        await click('从本地导入')
        await (await chooser).setFiles(upload('synthetic.mona-axis.json', eventAxis ? originalAxis : legacy ? axis : {...axis, selections:[]}))
        await button('开始计算').waitFor()
        const amount = page.locator('input[aria-label="结果套数"]')
        await amount.fill(legacy ? '1' : '2')
        await amount.press('Tab')
        let oldDamage
        if (legacy) {
            await select('计算方式','CPU 多线程')
            await button('即时').click()
            await button('开始计算').click()
            await button('恢复原装备').waitFor({timeout:mode === 'events-full' ? 90000 : 30000})
            await page.locator('.result-card').waitFor()
            oldDamage = await rendered()
            assert.ok(oldDamage > 0)
            assert.ok(workers.length > 0)
            assert.deepEqual(teamCalls(), [])
        }
        await button('管理计算配置').click()
        await page.locator('#team-axis-name').waitFor()
        if (eventAxis) {
            const source = page.locator('textarea[aria-label="动作时间轴 JSON"]')
            await source.waitFor()
            if (control) {
                assert.deepEqual(JSON.parse(await source.inputValue()),originalAxis.timeline)
                await button('转为动作轴').waitFor()
                assert.ok(wasm.length > 0)
                assert.deepEqual(errors,[])
                console.log(mode,oldDamage)
                return
            }
            await button('另存为新轴').click()
            await button('用于计算').click()
            await button('计算当前配装').click()
            await page.locator('.dps-events').waitFor()
            const rotation = current().request.team.rotation
            assert.equal(rotation.axis.format,'mona-action-axis')
            assert.equal(rotation.axis.timeline.length,mode === 'events-short' ? 10 : 34)
            assert.deepEqual(rotation.selections,[])
            assert.ok(current().result.summary.damage>0)
            await select('选择计算配置',previousAxis.title)
            await button('管理计算配置').click()
            const original = await page.locator('textarea[aria-label="动作时间轴 JSON"]').inputValue()
            assert.deepEqual(JSON.parse(original),originalAxis.timeline)
            if (legacy) assert.ok(wasm.length > 0)
            else assert.deepEqual(wasm,[])
            assert.deepEqual(errors,[])
            console.log(mode,{original:originalAxis.timeline.length, converted:rotation.axis.timeline.length, oldDamage, newDamage:current().result.summary.damage})
            return
        }
        if (legacy) {
            await button('倍率预览').click()
            await page.locator('.multiplier-summary').waitFor()
            await page.keyboard.press('Escape')
            assert.deepEqual(teamCalls(), [])
            await button('另存为新轴').click()
            assert.equal(await page.locator('#team-axis-name').inputValue(), axis.title+'（副本）')
        }
        const edit = page.locator('.editor')
        const hydro = page.locator('.action-track[data-slot="member2"] .action-block').first()
        await hydro.click()
        await button('反应').click()
        await click('蒸发')
        await button('完成').click()
        await button('倍率预览').click()
        const summary = page.locator('.multiplier-summary tbody tr')
        await summary.first().waitFor()
        assert.equal(await summary.count(), 4)
        await page.keyboard.press('Escape')
        await edit.getByText('用于计算', {exact:true}).click()
        await button('计算当前配装').click()
        await page.locator('.dps-events').waitFor()
        const initial = current()
        assert.equal(initial.request.team.profiles.flatMap(p=>p.artifacts).length, 0)
        assert.deepEqual(initial.request.team.rotation.selections, [{action:'columbina-e',part:'skill.cycle',reactions:['Vaporize']}])
        assert.ok(Math.abs(await rendered() - initial.result.summary.damage)<0.006)
        await button('查看状态').click()
        await button('伤害构成').click()
        const detail = page.getByRole('dialog', {name:'伤害构成'})
        await detail.waitFor()
        const description = (await detail.innerText()).replace(/\s+/g,' ')
        assert.match(description, /哥伦比娅 .+ 蒸发 期望伤害 4,851.46 .+ 增幅反应 2.1743 /)
        assert.ok(Math.abs(initial.result.summary.damage - 382136.83912578813) < 1e-6)
        await page.keyboard.press('Escape')
        if (legacy) {
            const before = teamCalls().length
            await select('选择计算配置', axis.title)
            await page.getByRole('combobox', {name:'搜索算法'}).waitFor()
            await page.locator('.dps-events').waitFor()
            assert.equal(await rendered(), oldDamage)
            await button('管理计算配置').click()
            await button('另存为新轴').waitFor()
            assert.equal(await page.locator('.manager aside button').count(), 2)
            await button('返回计算').click()
            assert.equal(teamCalls().length, before)
            await page.reload({waitUntil:'domcontentloaded'})
            await page.locator('.dps-events').waitFor()
            assert.equal(await rendered(), oldDamage)
            assert.equal(teamCalls().length, before)
            await select('选择计算配置', axis.title+'（副本）')
            await page.getByRole('combobox', {name:'搜索算法'}).waitFor({state:'detached'})
            await page.locator('.dps-events').waitFor()
            assert.ok(Math.abs(await rendered()-initial.result.summary.damage)<0.006)
            assert.ok(wasm.length > 0)
            assert.deepEqual(errors,[])
            console.log(mode,oldDamage,await rendered())
            return
        }
        await button('即时').click()
        await button('开始计算').click()
        await button('恢复原装备').waitFor({timeout:25000})
        await page.locator('.dps-events').waitFor()
        const best = calls.findLast(c=>c.operation==='joint')
        assert.equal(best.backend,'cpu')
        assert.equal(best.request.time_limit_ms,5000)
        assert.equal(best.request.limit,2)
        assert.equal(best.result.results.length,2)
        assert.equal(best.request.inventory.length,20)
        assert.equal(new Set(best.result.results[0].ids.flat()).size,20)
        assert.equal(current().result.summary.damage, best.result.results[0].damage)
        assert.ok(Math.abs(await rendered()-current().result.summary.damage)<0.006)
        await button('查看搭配结果').click()
        await page.locator('.tr-results-list .team-row').first().waitFor()
        await page.locator('.tr-results-list .team-row .tr-details').nth(1).click()
        await page.locator('.dps-events').waitFor()
        assert.equal(current().result.summary.damage, best.result.results[1].damage)
        await button('恢复原装备').click()
        await page.locator('.result-card').waitFor({state:'detached'})
        await button('计算当前配装').click()
        await page.locator('.dps-events').waitFor()
        assert.equal(current().result.summary.damage,initial.result.summary.damage)
        await page.reload({waitUntil:'domcontentloaded'})
        await page.locator('.dps-events').waitFor()
        assert.ok(Math.abs(await rendered() - initial.result.summary.damage) < 0.006)
        assert.deepEqual(workers,[])
        assert.deepEqual(wasm,[])
        assert.deepEqual(errors,[])
        console.log('native',initial.result.summary.damage,best.result.evaluated_teams,best.result.results.length,best.result.results[0].damage)
    } catch (error) {
        console.error(mode,error.message.slice(0, 400))
        await debug()
        throw error
    } finally {
        await context.close()
    }
}

const browser = await chromium.launch({channel:'chrome', headless:true, args:['--disable-background-networking']})
try {
    const modes = ['native','actions','events','events-short','table']
    for (const mode of process.argv.length > 4 ? process.argv.slice(4) : modes) {
        assert.ok(modes.includes(mode) || ['events-full','events-control'].includes(mode), mode)
        await session(browser, mode)
    }
} finally {
    await browser.close()
}
