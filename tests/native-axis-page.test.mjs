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
import { nativeEnabled, nativeDevices } from '../src/native/client.mjs'
import { teamDps } from '../src/wasm/team_dps.js'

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

test('native team page evaluates empty slots, scores and reopens a real candidate, then restores the original slots', {skip:!binary}, async t=>{
    const previous=process.env.VUE_APP_KUUTAR_NATIVE
    process.env.VUE_APP_KUUTAR_NATIVE='1'
    const scope=effectScope(),cleanup=[]
    t.after(()=>{
        cleanup.forEach(fn=>fn())
        scope.stop()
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
    const { team }=JSON.parse(read('docs/specs/native-rust-kernel/baseline/team-lunar-input.json'))
    const configuration={...team.rotation.axis,selections:[{action:'columbina-e',part:'skill.cycle',reactions:['Vaporize']}]}
    const tasks={},uid='synthetic',account={currentAccountId:ref(1),applyingCloud:ref(false)}
    const context={
        ...teamDpsHistoryStandIns(),...results,...options,...equipment,
        teamDps,teamDpsObjectiveValue,TEAM_ACTION_RULES_VERSION,characterPackages,
        changeTeamConstellation,defaultTeamCharacter,nativeEnabled,nativeDevices,normalizeEnemy,
        AUTO_WEAPON_FIELDS,AUTO_ARTIFACT_SETS,characterData,weaponData,artifactsData,
        locale:JSON.parse(read('src/i18n/generated/zh-cn.json')),
        ref,shallowRef,watch,computed,nextTick,AbortController,DOMException,performance,setInterval,clearInterval,console,
        onBeforeUnmount:fn=>cleanup.push(fn),onActivated:()=>{},onDeactivated:()=>{},
        defineProps:()=>({configuration,tasks,taskKey:8,axisFileName:'synthetic.json'}),
        defineEmits:()=>((_,value)=>{tasks[value.uid]={...tasks[value.uid],...value.state}}),
        usePresetStore:()=>({presets:ref({}),allFlat:ref([])}),
        useAccountStore:()=>account,useArtifactStore:()=>({artifacts:ref(inventory())}),
        useMiyousheStore:()=>({selectedUid:ref(uid),data:ref({entries:[]})}),
        useEnemy:()=>({enemyConfig:ref({level:100})}),
        recordUsage:()=>{},recordCharacterUsage:()=>{},showCalculationNotice:()=>{},
    }
    vm.createContext(context)
    scope.run(()=>vm.runInContext(setupScript(),context))
    await new Promise(resolve=>setImmediate(resolve))
    const page=context.ui
    assert.equal(page.computeBackend.value,'cpu')
    assert.deepEqual(page.nativeBackends.value.map(d=>d.value),['cpu','gpu/3'])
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
