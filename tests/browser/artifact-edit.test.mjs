// Run with the local Vue development server on 127.0.0.1:8080, Chrome installed
// and Playwright on the Node module path. Each run uses a new offline profile.
import test from 'node:test'
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'

const { chromium } = createRequire(import.meta.url)('playwright')
const warehouse = 'http://127.0.0.1:8080/#/artifacts'
const good = {
    format: 'GOOD', version: 3, source: 'Synthetic',
    artifacts: [{
        setKey: 'EmblemOfSeveredFate', slotKey: 'plume', level: 3, rarity: 5,
        mainStatKey: 'atk', location: '', lock: false,
        substats: [{ key: 'critRate_', value: 3.9 }, { key: 'critDMG_', value: 7.8 }, { key: 'atk_', value: 5.8 }],
    }],
}

async function importPieces(page, sample) {
    const click = label => page.getByText(label, { exact: true }).first().click()
    await page.goto(warehouse, { waitUntil: 'domcontentloaded' })
    await click('关闭统计')
    await click('以离线模式继续')
    await click('先自己逛逛')
    await page.goto(warehouse)
    await click('导入')
    await page.locator('input[type=file]').first().setInputFiles({
        name: 'GOOD.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(sample)),
    })
    await click('确定')
    await page.locator('[role=dialog] input:visible').last().fill('100000001')
    await page.getByText('确定', { exact: true }).last().click()
}

test('编辑圣遗物从 +4 升到 +8 时主词条联动，保存后重新打开仍为 +8 数值',async t=>{
    const browser=await chromium.launch({channel:'chrome',headless:true})
    t.after(()=>browser.close())
    const page=await browser.newPage({viewport:{width:1280,height:860}})
    page.setDefaultTimeout(8000)
    const sample=structuredClone(good)
    sample.artifacts[0].level=4
    sample.artifacts[0].substats.push({key:'hp',value:299})
    await importPieces(page,sample)
    await page.locator('button',{hasText:'死之羽'}).first().click()
    await page.getByText('只显示16级以上',{exact:true}).first().click()
    await page.locator('button.art-card',{hasText:'+4'}).first().click()
    const edit=page.getByRole('button',{name:'编辑',exact:true})
    await page.setViewportSize({width:390,height:844})
    await edit.click()
    const dialog=page.getByRole('dialog',{name:'编辑圣遗物'})
    const level=dialog.locator('.level-stepper input')
    const main=dialog.locator('.add-main-stat input[inputmode=decimal]')
    assert.equal(await main.inputValue(),'100')
    await level.fill('8')
    const preview=await main.inputValue()
    await dialog.locator('.sub-stat-card input[inputmode=decimal]').last().fill('598')
    await dialog.locator('.add-submit button').last().click()
    await edit.click()
    assert.deepEqual([preview,await level.inputValue(),await main.inputValue()],['152','8','152'])
})
