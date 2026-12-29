// Exercise the actual team page setup, converters, task snapshots, history,
// and native client. IPC is replaced by a CPU CLI process, not a browser or
// a device emulator. All identifiers and artifacts below are synthetic.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import vm from 'node:vm'
import ts from 'typescript'
import { ref, shallowRef, computed, watch, nextTick, effectScope } from 'vue'
import { teamDpsHistoryStandIns } from './helpers/team-dps-history-stand-ins.mjs'
import { AUTO_WEAPON_FIELDS, AUTO_ARTIFACT_SETS } from '../beta-data/equipment-axis-rules.mjs'
import * as equipment from '../beta-data/team-dps-equipment-support.mjs'
import * as options from '../beta-data/team-dps-weapon-options.mjs'
import * as results from '../beta-data/team-dps-result-view.mjs'
import { normalizeEnemy } from '../beta-data/enemy-interface.mjs'
import { teamDpsObjectiveValue } from '../beta-data/team-dps-numeric-rules.mjs'
import { changeTeamConstellation, defaultTeamCharacter } from '../beta-data/team-dps-character-rules.mjs'
import { TEAM_ACTION_RULES_VERSION } from '../beta-data/team-engine/rules-version.mjs'
import { characterPackages } from '../beta-data/team-engine/character-packages.mjs'
import characterData from '../src/assets/_gen_character.js'
import weaponData from '../src/assets/_gen_weapon.js'
import artifactsData from '../src/assets/_gen_artifact.js'
import desktop from '../src/native/desktop.cjs'
import { nativeDevices } from '../src/native/client.mjs'
import { teamDps } from '../src/native/team_dps.js'
import { slotLabels } from '../src/import/uid-import-review.mjs'
import { teamDamageShare } from '../src/pages/TeamOptimizationPage/team-results-presentation.mjs'

const read = name=>readFileSync(new URL('../'+name,import.meta.url),'utf8')
const binary = process.env.KUUTAR_NATIVE_BIN

function setupScript() {
    const page = read('src/pages/TeamOptimizationPage/TeamDpsPage.vue')
        .match(/<script setup lang="ts">([\s\S]*?)<\/script>/)[1]
    const converter = read('src/utils/converter.ts').replace(/import type \{[\s\S]*?from "@\/types\/artifact"/,'')
    const upgrade = read('src/utils/artifacts.ts').match(/export function upgradeArtifactConfig\([\s\S]*?\n\}/)[0]
    const snake = read('src/utils/common.js').match(/export function toSnakeCase\([\s\S]*?\n\}/)[0]
    const preset = read('src/utils/preset.js').split('export function artifactSetNamesToConstraintSetMode')[1]
    const code = [converter,upgrade,snake,'function artifactSetNamesToConstraintSetMode'+preset,page,
        'globalThis.ui={run,selected,selectedItems,selectedTrace,canEvaluate,computeBackend,nativeBackends,members,error,saveTask,readTaskFields,restoreTask,count,restoreEquipment,canRestoreEquipment,axisDurationMs};',
        'Object.assign(globalThis.ui,{equipPiece,selectResult,clearResults,output,nativePreview,damageShares,sortMetric,exportDebug});',
    ].join('\n').replace(/^import .*$/mg,'').replace(/^export /mg,'')
    return ts.transpileModule(code,{
        compilerOptions:{target:ts.ScriptTarget.ESNext,module:ts.ModuleKind.None},
    }).outputText
}

function inventory() {
    const all = new Map()
    for(let r=0;r<4;r++) {
        for(const [k,position] of ['flower','feather','sand','cup','head'].entries()) {
            const id=100*r+k+1
            const mainTag = k===0 ? {name:'lifeStatic',value:4780} : k===1
                ? {name:'attackStatic',value:311} : {name:'attackPercentage',value:.466}
            all.set(id,{id,position,setName:'gladiatorFinale',star:5,level:20,mainTag,normalTags:[],omit:false})
        }
    }
    return all
}

function mountPage(t, overrides={}) {
    const scope=effectScope(),cleanup=[]
    t.after(()=>{
        cleanup.forEach(fn=>fn())
        scope.stop()
    })
    const notices=[]
    const { team }=JSON.parse(read('docs/specs/native-rust-kernel/baseline/team-lunar-input.json'))
    const configuration={...team.rotation.axis,selections:[{action:'columbina-e',part:'skill.cycle',reactions:['Vaporize']}]}
    const tasks={},uid='synthetic',account={currentAccountId:ref(1),applyingCloud:ref(false)}
    const presets=ref({}), savedPresets=JSON.stringify(presets.value)
    const context={
        ...teamDpsHistoryStandIns(),...results,...options,...equipment,
        teamDps,teamDpsObjectiveValue,TEAM_ACTION_RULES_VERSION,characterPackages,
        changeTeamConstellation,defaultTeamCharacter,nativeDevices,normalizeEnemy,
        AUTO_WEAPON_FIELDS,AUTO_ARTIFACT_SETS,characterData,weaponData,artifactsData,
        locale:JSON.parse(read('src/i18n/generated/zh-cn.json')),
        ref,shallowRef,watch,computed,nextTick,AbortController,DOMException,performance,setInterval,clearInterval,console,
        onBeforeUnmount:fn=>cleanup.push(fn),onActivated:()=>{},onDeactivated:()=>{},
        defineProps:()=>({configuration,tasks,taskKey:8,axisFileName:'synthetic.json'}),
        defineEmits:()=>((_,value)=>{tasks[value.uid]={...tasks[value.uid],...value.state}}),
        usePresetStore:()=>({presets,allFlat:ref([])}),
        useAccountStore:()=>account,useArtifactStore:()=>({artifacts:ref(inventory())}),
        useMiyousheStore:()=>({selectedUid:ref(uid),data:ref({entries:[]})}),
        useEnemy:()=>({enemyConfig:ref({level:100})}),
        slotLabels, useNativeResult:()=>shallowRef({value:null,error:'',pending:false}),
        recordUsage:()=>{},recordCharacterUsage:()=>{},showCalculationNotice:(...args)=>notices.push(args),
        teamDamageShare,...overrides,
    }
    vm.createContext(context)
    scope.run(()=>vm.runInContext(setupScript(),context))
    return {page:context.ui,notices,uid,tasks,presets,savedPresets,history:context.calculationHistory}
}

test('zero-duration runs are blocked and a failed search cannot reuse or export the previous result', async t=>{
    const preview=shallowRef({duration:0}), calls=[], files=[], errors=[]
    const damage={expectation:0,critical:0,non_critical:0}
    const {page,uid,tasks,history}=mountPage(t,{
        nativeDevices:async()=>({gpu:[]}),
        useNativePreview:()=>({preview,error:ref('')}),
        teamDps:async(input, artifacts, {mode})=>{
            calls.push(mode)
            if(mode==='optimize')throw new Error('no matching team')
            return {results:[{...damage,duration:6.55,artifacts:[{},{},{},{}],
                character_damage:[damage,damage,damage,damage],eventTrace:{events:[]}}]}
        },
        isNative:true, exportTeamDpsResult:async data=>new Blob([JSON.stringify(data)]),
        saveText:async(text,type,name)=>files.push({data:JSON.parse(text),type,name}),
        usageStatsDebugInfo:()=>({}),patchDebugInfo:()=>({}),recordUsageUnlessCancelled:()=>{},
        console:{...console,error:e=>errors.push(e.message)},
    })
    await page.run('evaluate')
    await page.run('optimize')
    assert.deepEqual(calls,[])
    preview.value={duration:6.55}
    await page.run('evaluate')
    for(const mode of ['expectation','critical','non_critical']) {
        page.sortMetric.value=mode
        assert.deepEqual([...page.damageShares.value],[0,0,0,0])
    }
    await page.exportDebug()
    assert.equal(files[0].data.result.results[0].duration,6.55)
    await page.run('optimize')
    assert.deepEqual(errors,['no matching team'])
    assert.equal(page.output.value,null)
    assert.equal(page.selectedItems.value.length,0)
    assert.equal(tasks[uid].output,null)
    assert.equal(tasks[uid].context,null)
    assert.equal((await history.read(1,1)).output.results[0].duration,6.55)
    await page.exportDebug()
    assert.equal(files[1].data.error,'no matching team')
    assert.equal(files[1].data.result,null)
    for(const file of files) {
        assert.equal(file.name,'team-dps-debug.json')
        assert.equal(file.type,'application/json')
    }
})

test('native team page blocks shared gear, then evaluates empty slots, scores a candidate and restores the original slots', {skip:!binary}, async t=>{
    const previous=process.env.VUE_APP_KUUTAR_NATIVE
    process.env.VUE_APP_KUUTAR_NATIVE='1'
    t.after(()=>{
        if(previous===undefined)delete process.env.VUE_APP_KUUTAR_NATIVE
        else process.env.VUE_APP_KUUTAR_NATIVE=previous
    })
    const jobs=[]
    t.mock.method(desktop,'isTauri',()=>true)
    t.mock.method(desktop,'devices',async()=>({gpu:[{index:3,name:'Test',double_precision:true,extended_doubles:true}]}))
    t.mock.method(desktop,'cancel',async()=>{})
    t.mock.method(desktop,'open',async()=>({
        async run(job) {
            jobs.push(job)
            const request={...job.request}
            if(request.operation==='joint')request.max_evaluations=1
            const child=spawnSync(binary,[],{input:JSON.stringify(request),encoding:'utf8',maxBuffer:16*1024*1024})
            if(child.error)throw child.error
            if(child.status!==0)throw Error(child.stderr+child.stdout.slice(0,500))
            return JSON.parse(child.stdout)
        },
    }))
    const {page,notices,uid,tasks,presets,savedPresets}=mountPage(t)
    await new Promise(resolve=>watch([page.nativePreview.preview,page.nativePreview.error],resolve,{once:true}))
    assert.equal(page.nativePreview.error.value,'')
    assert.ok(page.axisDurationMs.value>0)
    assert.equal(page.computeBackend.value,'cpu')
    assert.deepEqual(page.nativeBackends.value.map(d=>d.value),['cpu','gpu/3'])
    const original=page.members.value.map(p=>p.artifactIds)
    const overlapping=[[1,2,3,4,5],[101,102,103,104,105],[1,202,3,204,205],[301,302,303,304,305]]
    page.members.value.forEach((p,r)=>{p.artifactIds=overlapping[r].slice()})
    const advice='请先调整角色预设，确保每件圣遗物只由一名角色穿戴，再重新配装。'
    await page.run('optimize')
    assert.deepEqual(notices,[['warning','兹白和莉奈娅的预设共用了生之花、时之沙。'+advice]])
    assert.equal(JSON.stringify(page.members.value.map(p=>p.artifactIds)),JSON.stringify(overlapping))
    page.members.value[3].artifactIds[1]=102
    await page.run('optimize')
    assert.deepEqual(notices[1],['warning','兹白和莉奈娅的预设共用了生之花、时之沙。哥伦比娅和叶洛亚的预设共用了死之羽。'+advice])
    assert.equal(jobs.some(job=>job.request.operation==='joint'),false)
    page.members.value.forEach((p,r)=>{p.artifactIds=original[r]})
    const slots=[-1,null,-1,null,-1]
    page.members.value[0].artifactIds=[...slots]
    assert.equal(page.canEvaluate.value,true)
    await page.run('evaluate')
    assert.equal(page.error.value,'')
    assert.ok(page.selected.value.expectation>0)
    assert.equal(page.selectedItems.value.flat().length,0)
    assert.deepEqual([...page.members.value[0].artifactIds],slots)
    const first=page.selectedTrace.value.events.find(e=>e.channel==='hits').states[0].value
    assert.equal(first.label,'万古潮汐·循环起点')
    assert.equal(first.native.vaporize.expectation,first.expectation)
    page.count.value=1
    page.computeBackend.value='gpu/3'
    await page.run('optimize')
    assert.equal(page.error.value,'')
    const requests=jobs.filter(j=>j.request.operation!=='team_preview')
    assert.deepEqual(requests.map(j=>j.request.operation),['team_result','joint','team_result'])
    assert.deepEqual(requests.map(j=>j.backend),['cpu','gpu','cpu'])
    assert.equal(requests[1].adapter,3)
    assert.equal(page.selectedItems.value.flat().length,20)
    const initial=page.selected.value.expectation
    const ranked=JSON.stringify(page.output.value.results)
    const piece=page.selectedItems.value[1][0]
    const hp=page.selected.value.panels[1].hp.compiled
    await page.equipPiece(1,0,null)
    assert.equal(page.error.value,'')
    assert.equal(page.selectedItems.value[1].length,4)
    assert.equal(page.members.value[1].artifactIds[0],-1)
    assert.ok(Math.abs(hp-page.selected.value.panels[1].hp.compiled-4780)<1e-6)
    assert.notEqual(page.selected.value.expectation,initial)
    const edited=page.selected.value.expectation
    assert.equal(JSON.stringify(page.output.value.results),ranked)
    page.saveTask()
    page.clearResults()
    page.restoreTask(uid)
    assert.equal(page.selected.value.expectation,edited)
    assert.equal(page.members.value[1].artifactIds[0],-1)
    assert.equal(JSON.stringify(presets.value),savedPresets)
    await page.equipPiece(1,0,piece)
    assert.equal(page.selected.value.expectation,initial)
    await page.equipPiece(2,0,piece)
    assert.equal(page.members.value[1].artifactIds[0],-1)
    assert.equal(page.members.value[2].artifactIds[0],piece.id)
    assert.equal(new Set(page.selectedItems.value.flat().map(a=>a.id)).size,19)
    await page.selectResult(0)
    assert.equal(page.selected.value.expectation,initial)
    assert.equal(page.selectedItems.value[1][0].id,piece.id)
    assert.equal(new Set(page.selectedItems.value.flat().map(a=>a.id)).size,20)
    assert.equal(page.canRestoreEquipment.value,true)
    page.saveTask()
    assert.equal(Object.hasOwn(tasks[uid].fields,'computeBackend'),false)
    assert.equal(tasks[uid].lastInput.team_dps.adapter,3)
    page.restoreTask(uid)
    assert.equal(page.computeBackend.value,'cpu')
    assert.equal(page.selectedItems.value.flat().length,20)
    page.restoreEquipment()
    assert.deepEqual([...page.members.value[0].artifactIds],slots)
})
