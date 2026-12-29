import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'
import {computed, ref} from 'vue'
import {PANEL_STATS} from '../beta-data/panel-search.mjs'
import {snapshotPreset} from '../src/utils/preset-workflow.mjs'
import {singleCalculatorInputs} from './helpers/single-calculator-inputs.mjs'

// Run the same preset conversion used for each team member and the Vue
// constraint controls without starting the native client or opening storage.
const read = file => readFileSync(new URL('../src/' + file, import.meta.url), 'utf8')
const source = ['utils/converter.ts', 'utils/preset.js', 'composables/constraint.ts']
    .map(file => read(file).replace(/^import type \{[\s\S]*?\} from [^\n]+/gm,'').replace(/^import .*$/gm,''))
    .join('\n')
const {outputText} = ts.transpileModule(source, {compilerOptions:{target:ts.ScriptTarget.ESNext,module:ts.ModuleKind.CommonJS}})
const api = {}
vm.runInNewContext(outputText,{exports:api,computed,ref,PANEL_STATS,artifactsData:{}})
const copy = value => JSON.parse(JSON.stringify(value))

test('team preset conflicts group slots by wearer and ignore empty or missing pieces', () => {
    const inventory = new Set([0, 1, 2, 3, 4, 5])
    const members = [
        {artifactIds:[0, 1, 2, -1, 999]},
        {artifactIds:[3, 1, 4, null, 999]},
        {artifactIds:[0, 1, 2, -1, null]},
        {artifactIds:[5, -1, null, null, 999]},
    ]
    assert.deepEqual(copy(api.teamPresetConflicts(members, inventory)), [
        {roles:[0, 2], slots:[0, 2]},
        {roles:[0, 1, 2], slots:[1]},
    ])
    assert.deepEqual(copy(api.teamPresetConflicts([{}, {artifactIds:[]}, members[0], members[3]], inventory)), [])
})

test('empty effective set selection warns before starting damage, panel or team searches', async () => {
    const notices = []
    const controls = api.useComputeConstraint()
    controls.constraintSetTypes.value = {four:false,pairs:false,loose:false}
    const env = {
        ...api, ...controls, optimizationRunning:ref(false), dynamicScoreState:ref({running:false}),
        calculationState:{active:null}, linkedTeam:null, optimizationMode:ref('damage'),
        invalidPanelRange:ref(false), invalidPanelSearchRange:ref(false),
        showCalculationNotice:(tone,text)=>notices.push([tone,text]),
        members:ref([{}, {}, {constraint:controls.presetConstraint.value}, {}]),
    }
    for (const [page, name] of [['NewArtifactPlanPage/NewArtifactPlanPage','handleOptimizeArtifact'],['TeamOptimizationPage/TeamDpsPage','run']]) {
        const script = read('pages/'+page+'.vue').match(/<script setup lang="ts">([\s\S]*?)<\/script>/)[1]
        const parsed = ts.createSourceFile('page.ts',script,ts.ScriptTarget.Latest,true)
        const fn = parsed.statements.find(node=>ts.isFunctionDeclaration(node) && node.name?.text===name)
        vm.runInNewContext(ts.transpileModule(fn.getText(parsed),{compilerOptions:{target:ts.ScriptTarget.ESNext}}).outputText,env)
    }
    env.handleOptimizeArtifact()
    env.optimizationMode.value = 'panel'
    env.handleOptimizeArtifact()
    await env.run('optimize')
    controls.constraintSetTypes.value.loose = true
    assert.equal(api.artifactSetSelectionError(controls.constraintSetMode.value),'')
    controls.constraintArtifactSet.value = ['gladiatorFinale']
    env.handleOptimizeArtifact()
    assert.equal(controls.constraintSetTypes.value.loose,true)
    assert.deepEqual(notices,Array(4).fill(['warning','请在计算设置页面选择计算的套装要求']))
    for (const mode of ['Any',{Set4:'GladiatorsFinale'},{Set22:['A','B']},{Selection:{pairs:true}}]) {
        assert.equal(api.artifactSetSelectionError(mode),'')
    }
})

test('set types and an unlimited name pool round-trip through solo, panel and team inputs', () => {
    const controls = api.useComputeConstraint()
    assert.equal(controls.constraintSetMode.value,'Any')
    const names = ['gladiatorFinale','wandererTroupe','emblemOfSeveredFate']
    controls.constraintArtifactSet.value = names
    controls.constraintSetTypes.value = {four:false,pairs:true,loose:true}
    const saved = snapshotPreset({constraint:controls.presetConstraint.value})
    const restored = api.useComputeConstraint()
    restored.restoreSetConstraint(saved.constraint)
    const expected = {Selection:{
        names:['GladiatorsFinale','WanderersTroupe','EmblemOfSeveredFate'],
        four:false,pairs:true,loose:false,
    }}
    const input = {constraint:restored.constraintInterface.value, buffs:[]}
    const page = singleCalculatorInputs(input,[],ref({}),ref('custom'))
    assert.deepEqual(copy(page.optimize().constraint.set_mode),expected)
    assert.deepEqual(copy(page.panel().constraint.set_mode),expected)
    assert.deepEqual(copy(api.convertPresetToWasmInterface(saved).constraint.set_mode),expected)
    restored.constraintArtifactSet.value = []
    assert.equal(restored.constraintSetMode.value.Selection.loose,true)
    assert.deepEqual(saved.constraint.setNames,names)
    restored.restoreSetConstraint({setNames:[]})
    assert.equal(restored.constraintSetMode.value,'Any')
    assert.deepEqual(copy(restored.constraintSetTypes.value),{four:true,pairs:true,loose:true})
})

test('one named set allows its four-piece, two allow both four-pieces and a mixed pair', () => {
    const mode = api.artifactSetNamesToConstraintSetMode
    assert.deepEqual(copy(mode(['gladiatorFinale'])),{Set4:'GladiatorsFinale'})
    const sets = ['gladiatorFinale','wandererTroupe']
    assert.deepEqual(copy(mode(sets)),{Selection:{
        four:true,pairs:true,loose:false,names:['GladiatorsFinale','WanderersTroupe'],
    }})
    assert.deepEqual(copy(mode(sets,{four:false,pairs:true,loose:true})),{Set22:['GladiatorsFinale','WanderersTroupe']})
    assert.deepEqual(copy(mode([],{four:false,pairs:false,loose:true})),{
        Selection:{names:[],four:false,pairs:false,loose:true},
    })
})
