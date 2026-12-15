import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import { compileScript, compileTemplate, parse } from '@vue/compiler-sfc'
import ts from 'typescript'
import * as vue from 'vue'
import * as generator from '../src/algorithms/dsl-generator.mjs'
import * as reactions from '../src/algorithms/reaction-labels.mjs'
import { createSingleCalculator } from '../src/native/single.mjs'
import { useNativeResult } from '../src/native/use-result.mjs'

function compile(name) {
    const filename = 'src/pages/' + name + '.vue'
    const { descriptor, errors } = parse(readFileSync(new URL('../' + filename, import.meta.url), 'utf8'), { filename })
    assert.deepEqual(errors, [])
    const script = compileScript(descriptor, {id: name})
    const template = compileTemplate({ filename, id: name, source:descriptor.template.content,
        compilerOptions:{bindingMetadata:script.bindings} })
    assert.deepEqual(template.errors, [])
    const compilerOptions = {module:ts.ModuleKind.CommonJS, target:ts.ScriptTarget.ES2020, esModuleInterop:true}
    return ts.transpileModule(script.content, {compilerOptions}).outputText
}

const setupScript = compile('NewArtifactPlanPage/DslGenerator')
const tick = () => new Promise(setImmediate)
const normal = {normal:{expectation:1}}
const direct = {...normal, direct_moonbloom:{expectation:2}}
const bad = {error:{stage:'skill', field:'index', reason:'synthetic error'}}

function fixture(t, {native = true, wide = true} = {}) {
    const calls = [], old = [], emitted = []
    const single = createSingleCalculator((request, {signal}) => new Promise((resolve, reject) => {
        calls.push({request, signal, resolve, reject})
    }))
    const character = {config:[], configSkill:[], skillMap1:[{index:0}, {index:1}], skillMap2:[], skillMap3:[]}
    const modules = {
        vue, 'radix-vue':{}, '@weapon':{weaponData:{HuntersBow:{}}}, '@buff':{buffData:{}},
        '@/assets/_gen_character.js':{Amber:character, Mona:{...character, skillMap1:[{index:9}]}},
        '../../../beta-data/dsl-skill-names.json':{Amber:['Normal11','Normal12'], Mona:{9:'Q1'}},
        '@/algorithms/dsl-generator.mjs':generator, '@/algorithms/reaction-labels.mjs':reactions,
        '@/native/client.mjs':{nativeEnabled:() => native}, '@/native/single.mjs':{single},
        '@/native/use-result.mjs':{useNativeResult}, '@/i18n/i18n':{useI18n:() => ({t:x => x, ta:x => x})},
    }
    const exports = {}
    runInNewContext(setupScript, {exports, require(name) {
        if (name.endsWith('.vue') || name.startsWith('~icons/')) return {}
        assert.ok(name in modules, name)
        return modules[name]
    }})
    const scope = vue.effectScope()
    t.after(() => scope.stop())
    const props = vue.reactive({
        active:true, wide,
        mona:native ? null : {CalculatorInterface:{get_damage_analysis(input, infusion) {
            old.push({input, infusion})
            if (input.skill.index === 1) throw Error('legacy error')
            return direct
        }}},
        input:{character:{name:'Amber', params:'NoConfig'}, weapon:{name:'HuntersBow', params:'NoConfig'},
            artifacts:[], buffs:[], enemy:{level:90}},
        modelValue:{character:'Amber', entries:[], states:[{name:'phase',
            buffs:[{name:'ATKFixed', config:{ATKFixed:{value:20}}}], weapon:{count:2}}]},
    })
    const view = scope.run(() => exports.default.setup(props, {expose(){}, emit(...args) {emitted.push(args)}}))
    return {scope, props, view, calls, old, emitted}
}

test('DSL manager and generator scripts and templates compile', () => {
    compile('DslManagementPage')
})

test('native generator batches hits, surfaces each error and preserves state overrides in generated DSL', async t => {
    const {props, view, calls, old, emitted} = fixture(t, {wide:false})
    await tick()
    assert.equal(calls.length, 0)
    view.showSkills.value = true
    await tick()
    assert.equal(calls.length, 1)
    assert.equal(calls[0].request.operation, 'character_preview')
    assert.equal(calls[0].request.infusion, null)
    assert.deepEqual(calls[0].request.skills, [{index:0, config:'NoConfig'}, {index:1, config:'NoConfig'}])
    view.infusion.value = 'Pyro'
    view.dialogState.value = 'phase'
    await tick()
    assert.equal(calls.length, 2)
    assert.equal(calls[0].signal.aborted, true)
    const {request} = calls[1]
    assert.equal(request.infusion, 'Pyro')
    assert.equal(request.input.weapon.params.HuntersBow.count, 2)
    assert.equal(request.input.buffs[0].config.ATKFixed.value, 20)
    assert.equal(props.input.buffs.length, 0)
    assert.equal(props.input.weapon.params, 'NoConfig')
    calls[1].resolve({analyses:[direct,bad]})
    await tick()
    calls[0].resolve({analyses:[normal,normal]})
    await tick()
    const rows = view.rows.value
    assert.deepEqual(rows[0].options.map(x => x.key), ['direct_moonbloom'])
    assert.equal(rows[1].error, '[skill] index synthetic error')
    view.add(rows[0])
    assert.equal(emitted[0][0], 'update:modelValue')
    assert.match(generator.generateDsl(emitted[0][1]), /Amber\.Normal11\(\{ fumo: "Pyro" \}\) @phase\nresult = hit1\.direct_moonbloom\.e/)
    view.showAll.value = true
    assert.equal(view.rows.value[0].options, generator.DSL_DAMAGE_TYPES)
    await tick()
    assert.equal(calls.length, 2)
    assert.equal(old.length, 0)
})

test('native preview never reuses a preceding character, propagates errors and cancels hidden or disposed work', async t => {
    const {props, view, calls, scope} = fixture(t)
    await tick()
    calls[0].resolve({analyses:[normal,normal]})
    await tick()
    assert.equal(view.rows.value.length, 2)
    props.modelValue.character = props.input.character.name = 'Mona'
    assert.equal(view.rows.value.length, 0)
    await tick()
    assert.equal(calls[1].request.skills[0].index, 9)
    calls[1].reject(Error('[ipc] synthetic transport error'))
    await tick()
    assert.equal(view.nativePreview.value.error, '[ipc] synthetic transport error')
    assert.equal(view.rows.value.length, 0)
    props.input.enemy.level++
    await tick()
    assert.equal(calls[2].request.input.enemy.level, 91)
    props.active = false
    await tick()
    assert.equal(calls[2].signal.aborted, true)
    calls[2].reject(Error('stale response'))
    await tick()
    assert.equal(view.nativePreview.value.error, '')
    props.active = true
    await tick()
    scope.stop()
    assert.equal(calls[3].signal.aborted, true)
})

test('legacy generator keeps per-skill preview and never contacts native transport', async t => {
    const {view, calls, old} = fixture(t, {native:false})
    await tick()
    assert.equal(view.rows.value[0].options[0].key, 'direct_moonbloom')
    assert.equal(view.rows.value[1].error, 'legacy error')
    assert.deepEqual(old.map(x => x.input.skill.index), [0,1])
    assert.equal(old[0].infusion, null)
    assert.equal(calls.length, 0)
})
