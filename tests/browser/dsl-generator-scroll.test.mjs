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

async function generatorBundle() {
    const entry = script(`
        import { createApp, h, ref } from 'vue'
        import UiDialog from '@/components/ui/UiDialog.vue'
        import Generator from '@/pages/NewArtifactPlanPage/DslGenerator.vue'
        const wide = matchMedia('(min-width: 1100px)').matches
        const model = ref({character:'Example', entries:[]})
        createApp({render: () => h(UiDialog, {modelValue:true, title:'配装设置', width:wide?'94vw':'560px'}, () => [
            h('div', {style:'height:96px'}, '伤害配装 · kuutar_dsl 生成器'),
            h(Generator, {modelValue:model.value, active:true, wide, input:{character:{}, buffs:[]},
                'onUpdate:modelValue': next => { model.value=next; window.added=next.entries.at(-1)?.token }}),
            h('button', '分享 kuutar_dsl'),
        ])}).mount('#app')
    `)
    const fixtures = {
        '@character': 'export const characterData={Example:{nameLocale:"示例",configSkill:[]}}, characterSettingFields=()=>[]',
        '@weapon': 'export const weaponData={}',
        '@buff': 'export const buffData={}',
        './DslParamFields.vue': 'export default {}',
        '@/i18n/i18n': 'export const useI18n=()=>({ta:s=>s,t:s=>s.slice(-2)})',
        '@/native/single.mjs': 'export const single={preview:async (_,skills)=>({hits:new Map(skills.map(s=>[s.index,{value:{}}]))})}',
        '@/algorithms/reaction-labels.mjs': 'export const damageReactionOptions=()=>[{key:"normal",label:"普通"}]',
        '@/algorithms/dsl-generator.mjs': `
            export const DSL_VALUES=[{key:'e',label:'期望'}], DSL_DAMAGE_TYPES=[{key:'normal',label:'普通'}]
            export const availableSkillRows=()=>Array.from({length:24},(_,index)=>({
                index,text:'伤害'+index,title:index===23?'元素爆发':'普通攻击',token:index===23?'Q':'N'+index
            }))
            export const generateDsl=()=>'', dslGeneratorInput=input=>input`,
    }
    const output = path.resolve('.cache/test/dsl-scroll')
    const compiler = webpack({
        mode:'development', devtool:false, entry, output:{path:output, filename:'dialog.js', publicPath:''},
        resolve:{extensions:['.ts','.js','.vue'],alias:{'@':path.resolve('src')}},
        module:{rules:[
            {test:/\.vue$/,loader:'vue-loader'},
            {test:/\.ts$/,loader:'ts-loader',options:{transpileOnly:true,appendTsSuffixTo:[/\.vue$/]}},
            {test:/\.css$/,use:['vue-style-loader','css-loader']},
        ]},
        plugins:[new VueLoaderPlugin(), new webpack.NormalModuleReplacementPlugin(/.*/, resource=>{
            if (resource.request.startsWith('~icons/')) resource.request=script('export default {render:()=>null}')
            else if (fixtures[resource.request]) resource.request=script(fixtures[resource.request])
        })],
    })
    compiler.outputFileSystem = fs
    const stats = await new Promise((resolve,reject)=>compiler.run((error,result)=>error?reject(error):resolve(result)))
    assert.equal(stats.hasErrors(),false,stats.toString({all:false,errors:true}))
    return fs.readFileSync(path.join(output,'dialog.js'),'utf8')
}

test('scrolling over DSL skills reaches and activates the final burst hit', async t => {
    const content = await generatorBundle()
    const browser = await chromium.launch({channel:'chrome',headless:true})
    t.after(()=>browser.close())
    for (const [width,height] of [[1152,540],[1280,720],[1920,1080],[960,540],[390,750]]) {
        const page = await browser.newPage({viewport:{width,height},reducedMotion:'reduce'})
        page.setDefaultTimeout(3500)
        page.on('pageerror', e=>console.error(e.message))
        await page.setContent('<div id="app"></div>')
        await page.addScriptTag({content})
        if (width<1100) await page.getByRole('button',{name:'添加技能伤害'}).click()
        const last = page.locator('.skill-add').last()
        await last.waitFor({state:'attached'})
        // Keep the pointer over the list. Locator.click() would auto-scroll and hide the bug.
        const picker = await page.locator('.generator-picker-content').boundingBox()
        await page.mouse.move(picker.x+50,Math.min(picker.y+100,height*0.8))
        for(let i=0;i<9;i++) {
            await page.mouse.wheel(0,400)
            await page.waitForTimeout(55)
        }
        const box = await last.boundingBox()
        const x=box.x+box.width/2, y=box.y+box.height/2
        assert.ok(await last.evaluate((button,{x,y})=>button.contains(document.elementFromPoint(x,y)),{x,y}),
            `last button is clipped at ${width}×${height}, y=${y}`)
        await page.mouse.click(x,y)
        assert.equal(await page.evaluate(()=>window.added),'Q')
        await page.close()
    }
})
