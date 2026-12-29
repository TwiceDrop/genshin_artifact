import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import vm from 'node:vm'
import ts from 'typescript'
import { computed, effectScope, nextTick, proxyRefs, ref, shallowRef, watch } from 'vue'
import { compileScript, parse } from '@vue/compiler-sfc'
import { nativeBatch } from '../beta-tools/native-stream.mjs'
import { teamEditorEnvironment } from './helpers/team-editor-environment.mjs'
import * as libraryApi from '../beta-data/team-dps-library.mjs'
import * as actionApi from '../beta-data/team-engine/action-config.mjs'
import { validateTeamDpsConfiguration } from '../beta-data/team-dps-config.mjs'
import { legacyActionAxis } from '../beta-data/team-engine/legacy-conversion.mjs'
import {
    emptyTeamDpsLibrary, exportTeamDpsConfiguration, importTeamDpsConfiguration,
} from '../beta-data/team-dps-library.mjs'
import { teamEventRows, packTeamDpsResult, unpackTeamDpsResult } from '../beta-data/team-dps-result-view.mjs'
import {
    copyAction, copyAsNativeAxis, hasSelections, previewLabels, reactionParts,
    replaceTimeline, traceLabels, updateReaction, sessionBackend, teamDevices,
} from '../src/pages/TeamOptimizationPage/native-axis.mjs'
import { previewRequest, useNativePreview } from '../src/pages/TeamOptimizationPage/native-preview.mjs'
import desktop from '../src/native/desktop.cjs'
import { nativeAnalysis, nativeDetailRows } from '../src/native/analysis.mjs'
import { nativeRotation, runNativeTeam, teamRequest, teamResponse } from '../src/native/native-team.mjs'
import { teamDps } from '../src/native/team_dps.js'

function fixture() {
    const path = new URL('../docs/specs/native-rust-kernel/baseline/team-lunar-input.json', import.meta.url)
    const { team } = JSON.parse(readFileSync(path, 'utf8'))
    const settings = {
        axis: { ...team.rotation.axis, selections: [] }, enemy_count: 1, frozen: true,
        damage_scope: 'single', initial_hp: [1, 1, 1, 1],
        initial_ids: team.profiles.map(p => p.artifacts.map(a => a.id)), enemy: team.profiles[0].enemy,
        compute_backend: 'cpu', result_count: 1, objective: 'damage', metric: 'expectation',
        minimum_artifact_level: 0, search_duration_ms: null,
    }
    return {
        input: { team_dps:settings, single_interfaces:team.profiles }, axis:team.rotation.axis,
        inventory:team.profiles.flatMap(p => p.artifacts), settings,
    }
}

test('legacy conversion reports every unsupported event without modifying the original', () => {
    const axis={members:[{character:'Skirk',slot:'a'}],timeline:[
        {id:'move',kind:'sprint',actor:'a',timeMs:1},
        {id:'damage',kind:'hp_change',actor:'a',timeMs:2,change:'damage'},
    ]}
    const saved=structuredClone(axis)
    assert.throws(()=>legacyActionAxis(axis),/move（sprint）.*damage（hp_change）/)
    assert.deepEqual(axis,saved)
})

test('old library entries remain unchanged when a new axis is copied, edited, exported and restored', () => {
    const { axis } = fixture()
    const library = emptyTeamDpsLibrary()
    const original = exportTeamDpsConfiguration(axis)
    const old = importTeamDpsConfiguration(library, original)
    const copy = copyAsNativeAxis(old.axis, 'new')
    assert.equal(hasSelections(old.axis),false)
    assert.equal(hasSelections(copy),true)
    assert.deepEqual(copy.selections,[])
    const picked = updateReaction(copy.selections,'columbina-e','skill.cycle','Vaporize',true)
    copy.selections = updateReaction(picked,'columbina-e','skill.cycle','ElectroCharged',true)
    const id = copyAction(copy,'columbina-e')
    copy.selections[1].reactions.pop()
    assert.deepEqual(copy.selections[0].reactions,['Vaporize','ElectroCharged'])
    const moved = structuredClone(copy.timeline)
    moved.find(row => row.id === id).timeMs = 1550
    replaceTimeline(copy, moved.reverse())
    assert.equal(copy.selections.length,2)
    const saved = importTeamDpsConfiguration(library,exportTeamDpsConfiguration(copy))
    assert.deepEqual(saved.axis,copy)
    assert.equal(exportTeamDpsConfiguration(old.axis),original)
    replaceTimeline(copy,copy.timeline.filter(row => row.id !== id))
    assert.equal(copy.selections.length,1)
    replaceTimeline(copy,copy.timeline.map(row => row.id==='columbina-e' ? {...row,action:'burst'} : row))
    assert.deepEqual(copy.selections,[])
    assert.equal(saved.axis.selections.length,2)
    saved.axis.selections[0].action='missing'
    assert.throws(() => exportTeamDpsConfiguration(saved.axis),/selections\[0\].*missing/)
})

async function mountAxisEditor(t,old,history) {
    const source=readFileSync(new URL('../src/pages/TeamOptimizationPage/TeamOptimizationWrapper.vue',import.meta.url),'utf8')
    const setup=source.match(/<script setup lang="ts">([\s\S]*?)<\/script>/)[1].replace(/^import .*$/mg,'')
    const code=ts.transpileModule(setup+'\nglobalThis.ui={draft,openManager,copyNativeDraft,confirmNoReactions,library,edit,saveDraft,applyReactions,autoSaveDraft,editingKey,createDraft,toggleMember,confirmMembers,openHistory,editingHistory,configurationOptions,selected,choose,pageRoot,setRowTime};',{
        compilerOptions:{target:ts.ScriptTarget.ESNext,module:ts.ModuleKind.None},
    }).outputText
    const key=libraryApi.teamDpsLibraryKey(1)
    const data=new Map([[key,structuredClone(old)]])
    const account={currentAccountId:ref(1),reloadGeneration:ref(0),applyingCloud:ref(false)}
    const env={
        ...teamEditorEnvironment,...libraryApi,...actionApi,validateTeamDpsConfiguration,legacyActionAxis,
        ref,shallowRef,computed,watch,onBeforeUnmount:fn=>t.after(fn),nativeEnabled:()=>true,
        useAccountStore:()=>account,useNativePreview:()=>({preview:shallowRef(null),error:ref('')}),
        useRoute:()=>({path:'/team-optimization',query:history?{history:'7'}:{}}),
        calculationHistory:{read:async()=>history},
        backend:{getItem:async k=>structuredClone(data.get(k)),setItem:async(k,v)=>data.set(k,structuredClone(v))},
        characterData:{},locale:{},console,
    }
    const scope=effectScope()
    t.after(()=>scope.stop())
    vm.createContext(env)
    scope.run(()=>vm.runInContext(code,env))
    await nextTick()
    await new Promise(resolve=>setImmediate(resolve))
    return {ui:env.ui,data,key}
}

test('missing local keys cannot delete the last axis or overwrite any configuration',()=>{
    const library=emptyTeamDpsLibrary()
    const {settings:{axis}}=fixture()
    for(const title of ['甲','乙','丙'])importTeamDpsConfiguration(library,JSON.stringify({...axis,title}))
    library.selectedId=2
    const before=structuredClone(library)
    for(const absent of [-7,8]){
        assert.throws(()=>libraryApi.deleteTeamDpsConfiguration(library,absent),/找不到本地计算配置/)
        assert.throws(()=>libraryApi.updateTeamDpsConfiguration(library,absent,axis),/找不到本地计算配置/)
        assert.deepEqual(library,before)
    }
    libraryApi.deleteTeamDpsConfiguration(library,2)
    assert.deepEqual(library.entries.map(entry=>entry.key),[1,3])
    assert.equal(library.selectedId,null)
})

test('history shows the snapshot and saves a separate axis without replacing other configurations',async t=>{
    const {settings:{axis}}=fixture()
    const old=emptyTeamDpsLibrary()
    for(const title of ['甲','乙'])importTeamDpsConfiguration(old,JSON.stringify({...axis,title}))
    const snapshot={...axis,title:'历史甲',selections:[{action:'columbina-e',part:'skill.cycle',reactions:['Vaporize']}]}
    const history={input:{team_dps:{axis:snapshot}},view:{axisFileName:'sample.json'}}
    const {ui,data,key}=await mountAxisEditor(t,old,history)
    await ui.openHistory()
    const active=ui.configurationOptions.value.find(o=>o.value===String(ui.selected.value.key))
    assert.equal(active.label,'历史记录 · 历史甲')
    await ui.choose(Number(active.value))
    ui.openManager()
    assert.equal(ui.editingHistory.value,true)
    assert.equal(ui.draft.value.title,'历史甲')
    await ui.saveDraft(false)
    assert.equal(ui.editingHistory.value,false)
    assert.equal(data.get(key).selectedId,2)
    assert.deepEqual(data.get(key).entries.slice(0,2),old.entries)
    assert.equal(data.get(key).entries[2].axis.title,'历史甲（副本）')
    assert.deepEqual(data.get(key).entries[2].axis.selections,snapshot.selections)
    ui.draft.value.title='独立新轴'
    await ui.saveDraft(true)
    assert.equal(ui.selected.value.key,3)
    assert.equal(ui.selected.value.axis.title,'独立新轴')
    assert.equal(snapshot.title,'历史甲')
    assert.equal(data.get(key).entries.length,3)
    assert.equal(data.get(key).selectedId,3)
    await ui.openHistory()
    ui.openManager()
    ui.draft.value.title='直接用于计算'
    await ui.saveDraft(true)
    assert.equal(ui.selected.value.key,4)
    assert.equal(ui.selected.value.axis.title,'直接用于计算')
    assert.deepEqual(data.get(key).entries.slice(0,2),old.entries)
})

test('autosave waits for focused input and retains the edited row and committed milliseconds',async t=>{
    const {settings:{axis}}=fixture()
    const old=emptyTeamDpsLibrary()
    importTeamDpsConfiguration(old,JSON.stringify(axis))
    const {ui,data,key}=await mountAxisEditor(t,old)
    ui.openManager()
    const row=ui.draft.value.timeline[1]
    ui.draft.value.title='时间测试'
    let focused=true
    ui.pageRoot.value={querySelector:()=>focused?{}:null}
    await ui.autoSaveDraft()
    assert.deepEqual(data.get(key),old)
    ui.setRowTime(row,6.55)
    focused=false
    await ui.autoSaveDraft()
    assert.equal(ui.draft.value.timeline[1],row)
    assert.equal(data.get(key).entries[0].axis.timeline[1].timeMs,6550)
    assert.equal(data.get(key).entries[0].axis.title,'时间测试')
})

test('the editor saves a fresh key for either old format and keeps the original selected until use', async t=>{
    const {axis}=fixture()
    const legacy=JSON.parse(readFileSync(new URL('../examples/team-dps/skirk-vodyanitsa-20_5.mona-axis.json',import.meta.url)))
    const old=emptyTeamDpsLibrary()
    for(const sample of [legacy,axis])importTeamDpsConfiguration(old,JSON.stringify(sample))
    const {ui,data,key}=await mountAxisEditor(t,old)
    ui.openManager()
    for(const [index,original] of old.entries.entries()) {
        const beforeCopy=structuredClone(data.get(key).entries)
        ui.edit(ui.library.value.entries[index])
        await ui.saveDraft(true)
        assert.deepEqual(data.get(key).entries,beforeCopy)
        ui.copyNativeDraft()
        await ui.autoSaveDraft()
        await ui.saveDraft(true)
        assert.equal(ui.editingKey.value,null)
        assert.deepEqual(data.get(key).entries,beforeCopy)
        if(index===0)ui.confirmNoReactions()
        assert.equal(ui.editingKey.value,null)
        assert.equal(ui.draft.value.format,'mona-action-axis')
        assert.equal(ui.draft.value.selections.length,0)
        assert.notEqual(ui.draft.value.id,original.axis.id)
        if(index===1)ui.applyReactions([{action:'columbina-e',part:'skill.cycle',reactions:['Vaporize']}])
        await ui.autoSaveDraft()
        assert.equal(ui.editingKey.value,index+3)
        assert.equal(data.get(key).selectedId,old.selectedId)
        assert.deepEqual(data.get(key).entries.slice(0,2),old.entries)
    }
    await ui.saveDraft(true)
    assert.equal(data.get(key).selectedId,4)
    assert.equal(data.get(key).entries[3].axis.selections[0].reactions[0],'Vaporize')
    ui.createDraft()
    for(const m of axis.members)ui.toggleMember(m.character)
    ui.confirmMembers()
    assert.equal(ui.draft.value.selections.length,0)
})

test('changing the edited axis cancels outstanding native previews and ignores late replies', {timeout:5000}, async t=>{
    const before=process.env.VUE_APP_KUUTAR_NATIVE
    process.env.VUE_APP_KUUTAR_NATIVE='1'
    const scope=effectScope()
    t.after(()=>{
        scope.stop()
        if(before===undefined)delete process.env.VUE_APP_KUUTAR_NATIVE
        else process.env.VUE_APP_KUUTAR_NATIVE=before
    })
    const pending=[],cancelled=[]
    let started
    const next=()=>new Promise(resolve=>{started=resolve})
    t.mock.method(desktop,'isTauri',()=>true)
    t.mock.method(desktop,'cancel',async id=>{cancelled.push(id)})
    t.mock.method(desktop,'open',async()=>({
        run:job=>new Promise(resolve=>{pending.push({job,resolve});started()}),
    }))
    const {axis,settings}=fixture()
    const draft=ref(axis)
    const state=scope.run(()=>useNativePreview(()=>[draft.value]))
    const ready=next()
    draft.value=settings.axis
    await ready
    assert.equal(pending[0].job.request.operation,'team_preview')
    const edited=next()
    draft.value.timeline[0].timeMs=10
    await edited
    assert.deepEqual(cancelled,[pending[0].job.id])
    assert.equal(pending[1].job.request.team.rotation.axis.timeline[0].timeMs,10)
    pending[1].resolve({duration:12})
    await new Promise(resolve=>setImmediate(resolve))
    assert.equal(state.preview.value.duration,12)
    pending[0].resolve({duration:99})
    await new Promise(resolve=>setImmediate(resolve))
    assert.equal(state.preview.value.duration,12)
    draft.value=axis
    await nextTick()
    assert.equal(state.preview.value,null)
    assert.equal(pending.length,2)
})

test('reaction choices follow only eligible Rust segments and retain their original ordinal', () => {
    const action='strike', part='second'
    const merged = updateReaction([{action,part,reactions:['Melt','Overload']}],action,part,'Vaporize',true)
    assert.deepEqual(merged[0].reactions,['Overload','Vaporize'])
    const selection = updateReaction([],action,part,{Crystallize:'Hydro'},true)
    const two = updateReaction(selection,action,part,{Crystallize:'Cryo'},true)
    const choices = reactionParts({segments:[
        {action,part:'first',options:[]},
        {action,part,options:[{Crystallize:'Hydro'},{Crystallize:'Cryo'}]},
        {action:'other',part,options:['Melt']},
    ]},action,two)
    assert.equal(choices.length,1)
    assert.equal(choices[0].ordinal,2)
    assert.deepEqual(choices[0].chosen,[{Crystallize:'Hydro'},{Crystallize:'Cryo'}])
    assert.deepEqual(updateReaction(two,action,part,{Crystallize:'Cryo'},false),selection)
    assert.deepEqual(reactionParts({segments:[]},action,selection)[0].options,[{Crystallize:'Hydro'}])
})

test('an unconverted axis cannot dispatch a calculator or a legacy worker', async () => {
    const {input,inventory,settings,axis}=fixture()
    const next=settings.axis
    settings.axis=axis
    await assert.rejects(teamDps(input,inventory,{mode:'evaluate'}),/旧轴已保留/)
    assert.throws(()=>teamRequest(input,inventory,'optimize'),/旧轴已保留/)
    settings.axis=next
    await assert.rejects(teamDps(input,inventory,{mode:'evaluate'}),{stage:'ipc',field:'platform'})
})

test('team requests support empty equipped slots without accepting unknown inventory IDs', async () => {
    const {input,inventory,settings}=fixture()
    settings.initial_ids[0]=[-1,null,3,4,5]
    settings.initial_ids[1]=[]
    settings.initial_ids[2]=null
    settings.compute_backend='gpu'
    settings.adapter=7
    input.single_interfaces[0].buffs=[{ name:'single-only' }]
    const current=teamRequest(input,inventory,'evaluate')
    assert.equal(current.operation,'team_result')
    assert.deepEqual(current.team.profiles.map(p=>p.artifacts.length),[3,0,0,5])
    assert.deepEqual(current.team.profiles[0].buffs,[])
    assert.deepEqual(current.team.rotation.selections,[])
    assert.equal(hasSelections(current.team.rotation.axis),false)
    const data=await runNativeTeam(input,inventory,{mode:'evaluate'},async (request,options)=>{
        assert.equal(options.backend,'cpu')
        assert.equal(options.adapter,undefined)
        assert.deepEqual(request,current)
        return {summary:summary(),panels:[{atk:1},{},{},{}],eventTrace:{events:[]}}
    })
    assert.equal(data.results[0].panels[0].atk.compiled,1)
    assert.equal(data.results[0].artifacts[0].sand,3)
    settings.initial_ids[0][1]=9876543
    assert.throws(()=>teamRequest(input,inventory,'evaluate'),/profiles\[0\].artifacts 9876543/)
})

function summary() {
    return {damage:10,dps:2,duration:5,branches:1,contributions:[1,2,3,4],critical:[2,4,6,8],non_critical:[1,1,1,1]}
}

test('joint search uses the selected adapter and retains stopped rows without treating cancel as stop', async () => {
    const {input,inventory,settings}=fixture()
    settings.search_duration_ms=10000
    settings.compute_backend='gpu'
    settings.adapter=7
    const progress=[]
    const stop=new AbortController()
    const run=(key,controller)=>runNativeTeam(input,inventory,{
        mode:'optimize',threads:2,[key]:controller.signal,onProgress:p=>progress.push(p),
    },async (request,options)=>{
        assert.equal(request.operation,'joint')
        assert.equal(request.threads,2)
        assert.equal(options.backend,'gpu')
        assert.equal(options.adapter,7)
        await new Promise(resolve=>setTimeout(resolve,15))
        const ready=performance.timeOrigin+performance.now()
        options.onProgress({evaluated:5,matched:3,best_dps:247286.12,candidates:0,candidate_space_known:false})
        const first=progress.at(-1)
        assert.ok(first.search_started_ms>=ready)
        assert.equal(first.search_deadline_ms,first.search_started_ms+10000)
        options.onProgress({evaluated:6,matched:3})
        assert.equal(progress.at(-1).search_deadline_ms,first.search_deadline_ms)
        controller.abort()
        assert.equal(options.signal.aborted,true)
        return {results:[{...summary(),ids:request.initial_ids}],cancelled:true}
    })
    const out=await run('stopSignal',stop)
    assert.equal(out.search_stop_reason,'stopped')
    assert.equal(out.results[0].critical,20)
    assert.equal(out.results[0].character_damage[2].expectation,3)
    assert.equal(progress[0].total_teams,null)
    assert.equal(progress[0].evaluated_teams,5)
    assert.equal(progress[0].feasible_teams,3)
    assert.equal(progress[0].best_dps,247286.12)
    assert.ok(Number.isFinite(progress[0].search_started_ms))
    await assert.rejects(run('signal',new AbortController()),{name:'AbortError'})
})

test('the CPU is available on both hosts and only usable adapter indices are offered',()=>{
    const gpu={name:'GPU',double_precision:true,extended_doubles:true}
    const devices=teamDevices([
        {...gpu,index:0,unavailable:'unavailable'},
        {...gpu,index:2,software:true},
        {...gpu,index:3,double_precision:false},
        {...gpu,index:4,extended_doubles:false},
        {...gpu,index:11},
    ])
    assert.deepEqual(teamDevices([]).map(d=>d.value),['cpu'])
    assert.deepEqual(devices.map(d=>d.value),['cpu','gpu/11'])
    assert.deepEqual(sessionBackend(devices[0].value),{compute_backend:'cpu'})
    assert.deepEqual(sessionBackend(devices[1].value),{compute_backend:'gpu',adapter:11})
})

test('the analysis dialog receives the original Rust breakdown for each branch',()=>{
    const base={element:'Cryo',kind:'damage',normal:{expectation:11},detail:{bonus:0.25},panel:{atk:12}}
    const melt={element:'Cryo',kind:'damage',melt:{expectation:25},detail:{amplification:2.3}}
    const result=nativeAnalysis({results:[base,melt]})
    assert.deepEqual(result,nativeAnalysis([base,melt]))
    assert.equal(nativeAnalysis(base).normal.expectation,11)
    assert.equal(result.nativeResults.melt,melt)
    assert.equal(result.melt.expectation,25)
    assert.deepEqual(nativeDetailRows(result.nativeResults.normal).map(r=>r.value),['25%','12'])
    assert.equal(nativeDetailRows(result.nativeResults.melt)[0].value,'2.3')
})

const binary=process.env.KUUTAR_NATIVE_BIN
test('two obsolete Furina infusions can be cleared one at a time while the full axis stays invalid', {skip:!binary},async t=>{
    const file=readFileSync(new URL('../src/pages/TeamOptimizationPage/NativeReactionDialog.vue',import.meta.url),'utf8')
    const {descriptor}=parse(file)
    const code=compileScript(descriptor,{id:'native-reaction-dialog'}).content
        .replace(/^import .*$/mg,'').replace('export default','globalThis.dialog =')
    const disabled=descriptor.template.content.match(/<UiButton variant="primary" :disabled="([^"]+)"/)[1]
    const {team}=JSON.parse(readFileSync(new URL('../docs/specs/native-rust-kernel/baseline/team-freeze-song-input.json',import.meta.url)))
    const {characters,freezable}=team.rotation
    characters[1].constellation=6
    team.profiles[1].character=characters[1]
    const axis={...team.rotation.axis,timeline:['skill','normal.1','normal.2'].map((action,i)=>({
        id:'cast'+i,kind:'action',actor:'hydro',action,timeMs:1000*i,
    })),selections:[1,2].map(i=>({action:'cast'+i,part:'normal.'+i,reactions:['Vaporize']}))}
    const request=body=>nativeBatch(binary,[body])[0]
    const evaluate=()=>request({operation:'team_result',team:{...team,rotation:nativeRotation(axis,characters,freezable)}})
    const before=evaluate()
    assert.ok(before.summary.damage>0)
    const normalElements=()=>request({operation:'rotation',rotation:nativeRotation({...axis,selections:[]},characters,freezable)})
        .segments.filter(segment=>segment.part.startsWith('normal.')).map(segment=>segment.element)
    assert.deepEqual(normalElements(),['Hydro','Hydro'])
    axis.timeline[0].timeMs=3000
    assert.deepEqual(normalElements(),['Physical','Physical'])
    const calls=[]
    const env={
        ...teamEditorEnvironment, computed,watch,ref,shallowRef,nativeRotation,AbortController,
        UiButton:{},UiCheckbox:{},TeamDialog:{},SimpleLoading:{},characterData:{},locale:{},
        console:{error:e=>assert.match(e.message,/Vaporize/)},
        async nativeRequest(body){
            calls.push(body.rotation)
            const result=request(body)
            if(result.error)throw new Error(result.error.reason)
            return result
        },
    }
    vm.runInNewContext(code,env)
    const next=()=>new Promise(resolve=>setImmediate(resolve))
    for(const i of [1,2]){
        assert.match(evaluate().error.reason,/Vaporize/)
        const scope=effectScope()
        t.after(()=>scope.stop())
        const action='cast'+i
        const ui=scope.run(()=>proxyRefs(env.dialog.setup({axis,characters,freezable,action},{expose(){},emit(){}})))
        const locked=()=>vm.runInNewContext(disabled,ui)
        await next()
        assert.equal(locked(),true)
        assert.deepEqual(Array.from(ui.rows[0].chosen),['Vaporize'])
        ui.change('normal.'+i,'Vaporize',false)
        await next()
        assert.equal(axis.selections.length,3-i,'the dialog edits an isolated draft')
        assert.equal(calls.at(-1).selections.length,2-i,'all sibling choices reach the kernel')
        assert.equal(!!ui.error,i===1)
        assert.equal(locked(),false,'the removal can be applied even if another action remains invalid')
        if(i===1){
            ui.change('arkhe','ElectroCharged',true)
            await next()
            assert.equal(locked(),true,'an invalid axis cannot add a different selection')
            ui.change('arkhe','ElectroCharged',false)
            await next()
            assert.equal(locked(),false)
        }
        axis.selections=JSON.parse(JSON.stringify(ui.selections))
        scope.stop()
    }
    assert.deepEqual(axis.selections,[])
    assert.ok(evaluate().summary.damage>0)
})

function run(request) {
    const child=spawnSync(binary,[],{input:JSON.stringify(request),encoding:'utf8',maxBuffer:16*1024*1024})
    if (child.error) throw child.error
    assert.equal(child.status,0,child.stderr+child.stdout.slice(0,500))
    return JSON.parse(child.stdout)
}

test('real native preview, team result, selected reactions and joint candidate agree on one axis', {skip:!binary},()=>{
    const {input,inventory,settings}=fixture()
    const axis=settings.axis
    const preview=previewLabels(axis,run(previewRequest(axis,input.single_interfaces.map(p=>p.character))))
    assert.equal(preview.duration,20.5)
    assert.equal(preview.roles[1].hits[0].label,'万古潮汐·循环起点')
    const current=teamRequest(input,inventory,'evaluate')
    const result=teamResponse(current,run(current),settings).results[0]
    const saved=unpackTeamDpsResult(JSON.parse(JSON.stringify(packTeamDpsResult(result))))
    assert.deepEqual(saved,result)
    const rows=teamEventRows(traceLabels(axis,result.eventTrace))
    const hits=rows.filter(r=>r.event.channel==='hits')
    assert.equal(hits.length,102)
    assert.ok(Math.abs(result.expectation-467560.46777315927)<1e-6)
    assert.ok(Math.abs(hits.reduce((n,r)=>n+r.contributions.expectation,0)-result.expectation)<1e-6)
    assert.ok(hits.some(h=>h.event.states[0].value.native.direct_mooncrystallize))
    const joint={...teamRequest(input,inventory,'optimize',1),max_evaluations:1}
    const top=teamResponse(joint,run(joint),settings).results[0]
    assert.equal(top.expectation,result.expectation)
    assert.deepEqual(top.artifacts,result.artifacts)
    axis.selections=[{action:'columbina-e',part:'skill.cycle',reactions:['Vaporize','ElectroCharged']}]
    const manual=teamRequest(input,inventory,'evaluate')
    const data=run(manual)
    const changed=teamEventRows(traceLabels(axis,data.eventTrace))
    const first=changed.find(row=>row.event.channel==='hits')
    assert.ok(first.event.states[0].value.native.vaporize)
    assert.ok(first.contributions.expectation>hits[0].contributions.expectation)
    const effects=changed.filter(row=>row.event.channel==='effects').map(r=>r.label)
    assert.ok(effects.includes('蒸发')&&effects.includes('感电')&&effects.includes('月结晶'))
    const recalc=run({...teamRequest(input,inventory,'optimize',1),max_evaluations:1})
    assert.equal(recalc.results[0].damage,data.summary.damage)
})

test('a lunar trigger overrides only hydro and a direct stellar strike keeps its dedicated formula', {skip:!binary},()=>{
    const {input,inventory,settings}=fixture()
    const axis=settings.axis
    axis.selections=[{action:'linnea-refresh',part:'pummeler/0/0',reactions:[{Crystallize:'Hydro'},{Crystallize:'Pyro'}]}]
    const lunar=run(teamRequest(input,inventory,'evaluate'))
    const rows=teamEventRows(traceLabels(axis,lunar.eventTrace)).filter(r=>{
        const hit=r.event.states[0].value
        return r.event.channel==='effects'&&hit.action==='linnea-refresh'&&hit.segment==='pummeler/0/0'
    })
    assert.deepEqual(rows.map(r=>r.label),['月结晶','火结晶'])
    assert.deepEqual(rows[0].event.states[0].value.priority[0].selected,{Crystallize:'Hydro'})
    const request=JSON.parse(readFileSync(new URL('../docs/specs/native-rust-kernel/baseline/team-stellar-cryo-input.json',import.meta.url)))
    request.operation='team_result'
    const before=run(request)
    request.team.rotation.selections=[{action:'traveler-q',part:'javelin/0',reactions:['Melt']}]
    const after=run(request)
    const contacts=after.eventTrace.events.map(r=>r.states[0].value)
        .filter(h=>h.action==='traveler-q'&&h.segment==='javelin/0')
    assert.equal(contacts.length,2)
    assert.equal(contacts[1].reaction,'Melt')
    assert.equal(contacts[1].source.Manual.effect,'Notify')
    assert.equal(contacts[0].native.melt,undefined)
    assert.ok(Math.abs(contacts[0].native.direct_stellarconduct.expectation-2180.83197376435)<1e-6)
    assert.equal(after.summary.damage,before.summary.damage)
})
