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

test('星超导摘要按当前来源合并增伤和双暴，编辑后同步更新', async t=>{
    const {root,vm} = mount(t,'Anastasya')
    vm.setValue(nativeAnalysis({
        kind:'damage',element:'Cryo',panel:{recipient:'Anastasya'},
        direct_stellarconduct:{non_critical:13320.95312775,critical:54815.7221207,expectation:50915.21383537},
        detail:{ratio:1,enemy_resistance:0.1,sources:{
            atk:{base:1000}, base_multiplier:{Field:0.5}, base_bonus:{Blessing:0.2},
            elemental_mastery:{EM:270}, bonus:{Party:2.2,SetBonus:0.4}, flat:{Extra:100},
            critical:{base:0.706}, reaction_critical:{Stars:0.2},
            critical_damage:{base:2.715}, reaction_critical_damage:{Weapon:0.4},
            elevation:{C2:0.05}, independent:{Skill:0.5}, final_multiplier:{Final:0.2},
        }},
    }))
    await nextTick()
    const summary = () => Object.fromEntries([...root.querySelectorAll('.stage-list dt')]
        .map(el=>[el.textContent,el.nextElementSibling.textContent]))
    assert.equal(root.querySelectorAll('.stage-list').length,1)
    const fields = summary()
    assert.equal(fields['反应基础系数'],'1.5')
    assert.equal(fields['元素精通增伤'],'71.3656%')
    assert.equal(fields['反应增伤'],'260%')
    assert.equal(fields['增伤乘区'],'4.3137')
    assert.equal(fields['独立倍率'],'1.5')
    assert.equal(fields['独立乘区'],'1.2')
    assert.equal(fields['固定伤害合计'],'100')
    assert.equal(fields['擢升乘区'],'1.05')
    assert.equal(fields['暴击率'],'90.6%')
    assert.equal(fields['暴击伤害'],'311.5%')
    assert.equal(fields['暴击期望乘区'],'3.8222')
    assert.equal(fields['抗性乘区'],'0.9')
    assert.ok(!('防御乘区' in fields) && !('增幅反应' in fields))
    const before = vm.selectedActualResult.expectation
    root.querySelector('input[aria-label="SetBonus"]').closest('.item').querySelector('.check-box').click()
    await nextTick()
    assert.equal(summary()['增伤乘区'],'3.9137')
    assert.ok(vm.selectedActualResult.expectation < before)
    const crit = root.querySelector('input[aria-label="Stars"]')
    crit.value='0.5'
    crit.dispatchEvent(new window.Event('change',{bubbles:true}))
    await nextTick()
    assert.equal(summary()['暴击率'],'100%')
    assert.equal(summary()['暴击期望乘区'],'4.115')
})

test('月感电摘要合并通用与专属加成，取消定额和精通后按当前数值重算',async t=>{
    const {root,vm} = mount(t,'Flins')
    vm.setValue(nativeAnalysis({
        kind:'direct',element:'Electro',panel:{recipient:'Flins'},
        direct_moonelectro:{non_critical:5802.5,critical:17407.5,expectation:8703.75},
        detail:{ratio:0.5,enemy_resistance:0.1,sources:{
            atk:{base:1000},elemental_mastery:{EM:400},res_minus:{Shred:0.3},
            direct_moonelectro_compose:{Personal:0.1},enhance_moon_reaction_compose:{Party:0.2},
            moonelectro_extra_fixed:{Extra:100},moon_reaction_damage_multiplier:{Independent:0.5},
            critical:{base:0.05},critical_moon_reaction:{Party:0.2},
            critical_damage:{base:1.5},direct_moonelectro_critical_damage:{Personal:0.5},
        }},
    }))
    await nextTick()
    const summary = () => Object.fromEntries([...root.querySelectorAll('.stage-list dt')]
        .map(el=>[el.textContent,el.nextElementSibling.textContent]))
    assert.equal(root.querySelectorAll('.stage-list').length,1)
    const fields = summary()
    assert.equal(fields['反应基础系数'],'3')
    assert.equal(fields['元素精通增伤'],'100%')
    assert.equal(fields['反应增伤'],'30%')
    assert.equal(fields['增伤乘区'],'2.3')
    assert.equal(fields['加成后本体'],'5,175')
    assert.equal(fields['固定伤害合计'],'100')
    assert.equal(fields['暴击率'],'25%')
    assert.equal(fields['暴击伤害'],'200%')
    assert.equal(fields['暴击期望乘区'],'1.5')
    assert.equal(fields['抗性乘区'],'1.1')
    for (const name of ['Extra','EM']) {
        root.querySelector('input[aria-label="'+name+'"]').closest('.item').querySelector('.check-box').click()
    }
    await nextTick()
    assert.equal(summary()['固定伤害合计'],'0')
    assert.equal(summary()['增伤乘区'],'1.3')
    assert.equal(summary()['加成后本体'],'2,925')
    assert.ok(Math.abs(vm.selectedActualResult.expectation-4826.25)<1e-7)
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
test('多人轴按命中状态展示单人同款来源，勾选只影响当前预览', {skip: !binary}, async t => {
    const {root, vm} = mount(t, 'Zibai')
    for (const [fixture, name, key] of [
        ['lunar','Zibai','direct_mooncrystallize'],
        ['freeze-song','Skirk','normal'],
        ['stellar-cryo','Anastasya','direct_stellarconduct'],
        ['stellar-beacon','Mitya','direct_stellarconduct'],
        ['stellar-swirl','Vesna','direct_stellarswirl'],
    ]) {
        const job = require('../docs/specs/native-rust-kernel/baseline/team-' + fixture + '-input.json')
        const view = JSON.parse(execFileSync(binary, {input:JSON.stringify({...job, operation:'team_result'}), maxBuffer:16*1024*1024}))
        const hits = view.eventTrace.events.filter(e=>e.channel==='hits').flatMap(e=>e.states.map(s=>s.value))
        const hit = hits.find(h=>h.native.panel.recipient===name && h.native[key] && h.index!=null)
        assert.ok(hit?.native.detail.sources, name + ' 缺少命中来源')
        const analysis = nativeAnalysis(hit.native)
        vm.setValue(analysis)
        await nextTick()
        assert.equal(vm.damageType,key)
        for (const field of ['expectation','critical','non_critical']) {
            assert.ok(Math.abs(vm.selectedActualResult[field]-hit[field])<1e-7, name + ' ' + field)
        }
        const before = root.querySelector('.damage-metrics dd').textContent
        const item = [...root.querySelectorAll('.themed-composition .item')].find(el=>el.textContent.includes('技能倍率'))
        assert.ok(item, name)
        item.querySelector('.check-box').click()
        await nextTick()
        assert.notEqual(root.querySelector('.damage-metrics dd').textContent, before, name)
        vm.setValue(analysis)
        await nextTick()
        assert.equal(root.querySelector('.damage-metrics dd').textContent, before)
    }
})

test('单人治疗明细分别显示治疗者加成和受治疗加成', {skip:!binary}, async t=>{
    const {root,vm} = mount(t,'Ifa')
    const {character,weapon,skill} = require('../docs/specs/native-rust-kernel/baseline/observations.json').branches[0]
    const input = {character,weapon,skill,artifacts:[],buffs:[
        {name:'HealingBonus',config:{HealingBonus:{p:35}}},
        {name:'IncomingHealingBonus',config:{IncomingHealingBonus:{p:15}}},
    ]}
    vm.setValue(await calc.analysis(input,'None'))
    await nextTick()
    const values = [...root.querySelectorAll('.native-detail dt')].map(el=>[el.textContent,el.nextElementSibling.textContent])
    assert.deepEqual(values.filter(([label])=>label==='受治疗加成'), [['受治疗加成','15%']])
    assert.deepEqual(values.filter(([label])=>label==='治疗加成'), [['治疗加成','35%']])
})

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
        artifacts:[],buffs:[
            {name:'ElementalMastery',config:{ElementalMastery:{value:430}}},
            {name:'EnhanceOrdinaryReaction',config:{EnhanceOrdinaryReaction:{p:25}}},
            {name:'FinalDamageMultiplier',config:{FinalDamageMultiplier:{p:150}}},
        ],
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
                assert.ok(Math.abs(vm.selectedActualResult.expectation-data.normal.expectation*base*1.25)<1e-7)
                assert.ok(Math.abs(data[key].expectation-data.normal.expectation*base*(1.25+25*430/(9*1830)))<1e-7)
            }
            if (key==='spread' || key==='aggravate') {
                const base = 1446.8535 * (key==='spread' ? 1.25 : 1.15)
                assert.ok(Math.abs(vm.nativeOrdinaryPreview.detail.fixed-data.nativeResults.normal.detail.fixed-base*1.25)<1e-7)
            }
            item.querySelector('.check-box').click()
            await nextTick()
            assert.equal(metric(),before)
        }
    }
})
