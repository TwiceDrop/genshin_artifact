import test from 'node:test'
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {createRequire} from 'node:module'
import {readFileSync} from 'node:fs'
import {resolve} from 'node:path'
import {JSDOM} from 'jsdom'
import {nativeAnalysis} from '../src/native/analysis.mjs'
import {createSingleCalculator} from '../src/native/single.mjs'

const dom = new JSDOM('<main></main>', {pretendToBeVisual:true})
for (const key of ['window','document','HTMLElement','Element','SVGElement','Node','MutationObserver','CustomEvent','getComputedStyle','requestAnimationFrame','cancelAnimationFrame']) globalThis[key] = dom.window[key]
const require = createRequire(import.meta.url)
const {createApp,nextTick} = require('vue')
const {parse,compileScript} = require('@vue/compiler-sfc')
const ts = require('typescript')

// Compile both Options API templates and script setup children, including the real Radix controls.
require.extensions['.vue'] = (mod, filename) => {
    const {descriptor} = parse(readFileSync(filename,'utf8'),{filename})
    const script = compileScript(descriptor,{id:'detail',inlineTemplate:true})
    const js = ts.transpileModule(script.content,{compilerOptions:{
        module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2020,esModuleInterop:true,
    }}).outputText
    const local = createRequire(filename)
    new Function('require','exports',js)(id => {
        if (id === '@/i18n/i18n') return {useI18n:()=>({ta:key=>key})}
        if (id === '@/constants/levelMultiplier') return {LEVEL_MULTIPLIER:[]}
        return local(id.startsWith('@/') ? resolve('src',id.slice(2)) : id)
    },mod.exports)
    if (!descriptor.scriptSetup) mod.exports.default.template = descriptor.template.content
}
const Dialog = require('../src/components/display/DamageAnalysis/DamageAnalysis.vue').default
const tables = require('../kuutar_core/src/skills/tables.json')
function mount(t,name) {
    const app = createApp(Dialog,{characterName:name,characterLevel:90,enemyConfig:{},shadcn:true})
    for (const icon of ['i-ep-minus','i-ep-check']) app.component(icon,{render:()=>null})
    const root = document.querySelector('main')
    const vm = app.mount(root)
    t.after(()=>app.unmount())
    return {root,vm}
}

// This UI contract also runs on machines without a compiled native CLI.
test('蒸发修改攻击力，普通页签与重新打开的明细不受影响',async t=>{
    const {root,vm} = mount(t,'Amber')
    const row = (key,base) => ({
        kind:'damage',element:'Pyro', [key]:{expectation:500*base,critical:500*base,non_critical:500*base},
        detail:{owner_level:90,target_level:90,sources:{
            atk:{角色基础攻击:1000},atk_ratio:{技能倍率:1},
            ...(key==='normal' ? {} : {reaction_base:{反应基础系数:base}}),
        }},
    })
    const data = nativeAnalysis([row('normal',1),row('vaporize',1.5)])
    vm.setValue(data)
    await nextTick()
    const select = async key=>{
        root.querySelector('.ui-segment[value="'+key+'"]').click()
        await nextTick()
        return root.querySelector('.damage-metrics dd').textContent
    }
    assert.equal(await select('vaporize'),'750')
    const input = root.querySelector('.ordinary-sources input[type=number]')
    input.value='2000'
    input.dispatchEvent(new window.Event('change',{bubbles:true}))
    await nextTick()
    assert.equal(root.querySelector('.damage-metrics dd').textContent,'1,500')
    assert.equal(root.querySelector('.native-detail dd').textContent,'2,000')
    assert.equal(await select('normal'),'500')
    assert.equal(await select('vaporize'),'1,500')
    vm.setValue(data)
    await nextTick()
    assert.equal(await select('vaporize'),'750')
})

test('四人命中来源小计随勾选变化，停用期间仍能编辑，空分组不占位', async t=>{
    const {root,vm} = mount(t,'Amber')
    vm.enemyConfig.level = 90
    vm.enemyConfig.pyro_res = 0
    vm.setValue({team_hit:true, element:'Pyro', normal:{expectation:100,critical:100,non_critical:100},
        atk:{角色基础攻击:120,武器基础攻击:80},atk_ratio:{技能倍率:1},event_probability:0.5,target_count:2})
    await nextTick()
    assert.equal(root.querySelectorAll('.damage-metrics dd').length,3)
    assert.equal(root.querySelectorAll('.composition-region').length,1)
    const card = root.querySelector('.themed-composition')
    const subtotal = ()=>card.querySelector('.source-heading strong').textContent
    const metric = ()=>root.querySelector('.damage-metrics dd').textContent
    assert.equal(subtotal(),'200')
    assert.equal(metric(),'100')
    card.querySelector('.check-box').click()
    await nextTick()
    assert.equal(subtotal(),'80')
    assert.equal(metric(),'40')
    const input = card.querySelector('.excluded input')
    assert.equal(input.disabled,false)
    input.value='140'
    input.dispatchEvent(new window.Event('change',{bubbles:true}))
    await nextTick()
    assert.equal(subtotal(),'80')
    card.querySelector('.check-box').click()
    await nextTick()
    assert.equal(subtotal(),'220')
    assert.equal(metric(),'110')
})

test('治疗、护盾使用单值摘要，旧月笼谐奏保留只读来源和四位精度',async t=>{
    const {root,vm} = mount(t,'Columbina')
    const normal = {expectation:1234.5678, critical:2000, non_critical:1000}
    for (const [kind,label] of [['heal','治疗量'],['shield','护盾量']]) {
        vm.setValue(nativeAnalysis({kind,element:'Hydro',normal,detail:{scaling:900}}))
        await nextTick()
        assert.equal(root.querySelectorAll('.damage-metrics dd').length,1)
        assert.equal(root.querySelector('.damage-metrics dt').textContent,label)
        assert.equal(root.querySelector('.damage-metrics dd').textContent,'1,234.57')
    }
    vm.enemyConfig.geo_res = 0.1
    vm.setValue({element:'Geo',team_hit:true,damage_kind:'lunarCrystallize',normal,critical:{初始值:.1234}})
    await nextTick()
    assert.equal(root.querySelectorAll('.damage-metrics').length,1)
    assert.equal(root.querySelector('.damage-metrics dd').textContent,'1,234.5678')
    assert.match(root.querySelector('.lunar-detail').textContent,/初始值.*0\.1234/)
    assert.equal(root.querySelectorAll('input').length,0)
})

const binary = process.env.KUUTAR_NATIVE_BIN
const calc = createSingleCalculator(job=>JSON.parse(execFileSync(binary,{input:JSON.stringify(job)})))
for (const [name,index,weapon,keys] of [
    ['Amber',6,'HuntersBow',['normal','melt','vaporize']],
    ['Fischl',6,'HuntersBow',['normal','aggravate']],
    ['Collei',5,'HuntersBow',['normal','spread']],
    ['Nefer',11,'ApprenticesNotes',['direct_moonbloom']],
    ['Cyno',11,'BeginnersProtector',['direct_stellarconduct']],
]) test(name+' 原生明细切换、来源与重算',{skip:!binary},async t=>{
    const config = fields => fields.length ? {[name]:Object.fromEntries(fields.map(f=>[f.name,f.value]))} : 'NoConfig'
    const input = {
        character:{name,level:90,ascend:false,constellation:0,skill1:1,skill2:1,skill3:1,params:config(tables[name].params)},
        weapon:{name:weapon,level:90,ascend:false,refine:1,params:'NoConfig'},
        artifacts:[],buffs:[{name:'ElementalMastery',config:{ElementalMastery:{value:430}}}],
    }
    const skill = {index,config:config(tables[name].options)}
    const preview = (await calc.preview(input,[skill],'None')).hits.get(index)
    assert.equal(preview.error,'')
    const analysis = await calc.analysis({...input,skill},'None')
    const {root,vm} = mount(t,name)
    for (const data of [preview.value,analysis]) {
        vm.setValue(data)
        await nextTick()
        for (const key of keys) {
            const tab = [...root.querySelectorAll('.ui-segment')].find(el=>el.value===key)
            assert.ok(tab,key+' '+root.textContent.slice(0,100))
            tab.click()
            await nextTick()
            assert.equal(vm.damageType,key)
            for (const field of ['expectation','critical','non_critical']) {
                assert.ok(Math.abs(vm.selectedActualResult[field]-data[key][field])<1e-7,key+' '+field)
            }
            const metric = ()=>root.querySelector('.damage-metrics dd').textContent
            assert.equal(metric(),data[key].expectation.toLocaleString('zh-CN',{maximumFractionDigits:key.startsWith('direct_moon') ? 4 : 2}))
            const sources = [...root.querySelectorAll('.themed-composition .item')]
            assert.ok(sources.length,key+' 缺少可编辑来源')
            const item = key==='normal' ? sources.find(el=>el.textContent.includes('武器基础攻击')) :
                sources.find(el=>el.querySelector('input[type=number]').value==='430')
            assert.ok(item,key+' '+root.textContent)
            const before = metric()
            item.querySelector('.check-box').click()
            await nextTick()
            assert.notEqual(metric(),before)
            if (key==='melt' || key==='vaporize') {
                const base = key==='melt' ? 2 : 1.5
                assert.ok(Math.abs(vm.selectedActualResult.expectation-data.normal.expectation*base)<1e-7)
                assert.ok(Math.abs(data[key].expectation-data.normal.expectation*base*(1+25*430/(9*1830)))<1e-7)
            }
            if (key==='spread' || key==='aggravate') {
                const base = 1446.8535 * (key==='spread' ? 1.25 : 1.15)
                assert.ok(Math.abs(vm.nativeOrdinaryPreview.detail.fixed-data.nativeResults.normal.detail.fixed-base)<1e-7)
            }
            item.querySelector('.check-box').click()
            await nextTick()
            assert.equal(metric(),before)
        }
    }
})
