import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import { compileScript, compileTemplate, parse } from '@vue/compiler-sfc'
import ts from 'typescript'
import * as vue from 'vue'
import { renderToString } from 'vue/server-renderer'
import * as view from '../beta-data/team-dps-result-view.mjs'
import { traceLabels } from '../src/pages/TeamOptimizationPage/native-axis.mjs'

const filename = 'src/pages/TeamOptimizationPage/TeamDpsEvents.vue'
const {descriptor, errors} = parse(readFileSync(new URL('../' + filename, import.meta.url), 'utf8'), {filename})
assert.deepEqual(errors, [])
const script = compileScript(descriptor, {id:'team-events'})
const template = compileTemplate({id:'team-events', filename, source:descriptor.template.content,
    compilerOptions:{bindingMetadata:script.bindings}})
assert.deepEqual(template.errors, [])

const box = {inheritAttrs:false, setup(_, {slots}) { return () => vue.h('div', slots.default?.()) }}
const modules = {
    vue,
    'radix-vue':{TabsRoot:box, TabsList:box, TabsTrigger:box, TabsContent:box},
    '@/components/ui/UiButton.vue':box, './TeamTablePagination.vue':box,
    '@/i18n/i18n':{useI18n:() => ({locale:'zh-CN'})},
    '../../../beta-data/team-dps-result-view.mjs':view,
}

function load(source) {
    const exports = {}
    const compilerOptions = {module:ts.ModuleKind.CommonJS, target:ts.ScriptTarget.ES2020, esModuleInterop:true}
    runInNewContext(ts.transpileModule(source, {compilerOptions}).outputText, {
        exports, require(name) { assert.ok(name in modules, name); return modules[name] },
    }, {filename})
    return exports
}

const component = load(script.content).default
const {render} = load(template.code)
const labels = ['兹白', '哥伦比娅', '莉奈娅', '叶洛亚']
const axis = {members:[{slot:'source', character:'Linnea'}], timeline:[]}
function table(trace, channel, id) {
    return renderToString(vue.createSSRApp({...component, render, setup(props, context) {
        const state = component.setup(props, context)
        state.selectChannel(channel)
        if (id) state.selectEvent(id)
        return state
    }}, {trace, labels}))
}
function event(channel, id, ...values) {
    return {channel, id, probability:1, states:values.map((value,state) => ({value, state, probability:1 / values.length}))}
}

const damage = {label:'月笼谐奏', time:6, role:1, active:3, trigger:2, part:0, target:0,
    element:'Geo', expectation:50, critical:60, non_critical:40}

test('the hit table distinguishes a contributor, trigger and active character across states', async () => {
    const trace = {events:[event('hits', 'h', damage, {...damage, active:0})]}
    const old = structuredClone(trace)
    const translated = traceLabels(axis, trace)
    const header = await table(translated, 'hits')
    assert.match(header, /哥伦比娅/)
    assert.match(header, /岩 · 第1段 · 目标 1/)
    assert.doesNotMatch(header, /前台/)
    const details = await table(translated, 'hits', 'h')
    assert.match(details, /前台 叶洛亚 · 莉奈娅触发/)
    assert.match(details, /前台 兹白 · 莉奈娅触发/)
    assert.deepEqual(trace, old)
    assert.equal(view.teamEventRows(translated)[0].contributions.expectation, 50)
})

test('applications appear once in the existing effects tab with target, segment and ICD outcome', async () => {
    const app = {action:'skill', kind:'application', role:2, active:3, time:3, targets:[1], part:1, gauge:1, element:'Geo'}
    const trace = traceLabels(axis, {events:[
        event('applications', 'accepted', {...app, accepted:true}),
        event('applications', 'blocked', {...app, part:2, accepted:false}),
        event('effects', 'manual', {...app, kind:'activate', reaction:{Crystallize:'Pyro'}, trigger:2}),
    ]})
    const html = await table(trace, 'effects')
    assert.equal(html.match(/施加岩元素/g).length, 2)
    assert.match(html, /第2段 · 目标 2 · 1U · 生效/)
    assert.match(html, /第3段 · 目标 2 · 1U · 未触发/)
    assert.match(html, /火结晶/)
    assert.match(html, /前台 叶洛亚 · 莉奈娅触发/)
    const detail = await table(trace, 'effects', 'blocked')
    assert.match(detail.replace(/<!--.*?-->/g, ''), /<td[^>]*>未触发<\/td>/)
    assert.doesNotMatch(await table(trace, 'hits'), /施加岩元素|火结晶/)
    assert.ok(view.teamEventRows(trace).every(row => row.contributions === null))
})

test('existing event records without native trace annotations keep their saved labels and layout', async () => {
    const old = {events:[event('hits', 'h', {role:0, time:1, label:'合成旧轴', expectation:12, critical:17, non_critical:10})]}
    const saved = JSON.stringify(old)
    const html = await table(old, 'hits', 'h')
    assert.match(html, /合成旧轴/)
    assert.doesNotMatch(html, /前台|触发|目标 |undefined|NaN/)
    assert.equal(JSON.stringify(old), saved)
})
