import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import test from 'node:test'
import ts from 'typescript'
import {JSDOM} from 'jsdom'
import {compileScript,parse} from '@vue/compiler-sfc'
import artifactsData from '../src/assets/_gen_artifact.js'
import {editedPresetSnapshot} from '../src/utils/preset-workflow.mjs'
import {createSingleCalculator} from '../src/native/single.mjs'

const {window} = new JSDOM('<main></main>')
for (const key of ['window','document','Element','HTMLElement','SVGElement','Node']) globalThis[key] = window[key]
const vue = await import('vue')
const read = path => readFileSync(new URL('../' + path, import.meta.url), 'utf8')
function load(source, imports) {
    const {outputText} = ts.transpileModule(source, {compilerOptions:{
        module:ts.ModuleKind.CommonJS, target:ts.ScriptTarget.ES2020,
    }})
    const exports = {}
    new Function('require','exports','ref','computed','watch', outputText)(
        key => imports[key], exports, vue.ref, vue.computed, vue.watch)
    return exports
}
const converter = load(read('src/utils/converter.ts'), {'@/assets/_gen_artifact':{default:artifactsData}})
function setup() {
    const pieces = ['flower','feather','sand','cup','head'].map((position,id)=>({
        id,position,setName:'gladiatorFinale',star:5,level:20,omit:false,
        mainTag:[{name:'lifeStatic',value:4780},{name:'attackStatic',value:311},
            {name:'attackPercentage',value:0.466},{name:'waterBonus',value:0.466},{name:'critical',value:0.311}][id],
        normalTags:[{name:'criticalDamage',value:0.202},{name:'recharge',value:0.117}],
    }))
    const inventory = vue.ref(new Map(pieces.map(p=>[p.id,p])))
    const {use5Artifacts} = load(read('src/composables/artifact.ts'), {
        '@/store/pinia/artifact':{useArtifactStore:()=>({artifacts:inventory})},
        '@/utils/preset-workflow.mjs':{editedPresetSnapshot},
        '@/utils/converter':converter, '@artifact':{artifactsData},
        '@/utils/artifacts':{newDefaultArtifactConfigForWasm:()=>({})},
        '@/i18n/i18n':{useI18n:()=>({})},
    })
    const gear = use5Artifacts()
    gear.artifactIds.value = [0,1,2,3,4]
    return {gear,inventory}
}

test('带入简化结果并重新载入后可恢复专业草稿及其同词条模拟，队友占用只属于带入稿', async ()=>{
    const page = read('src/pages/NewArtifactPlanPage/NewArtifactPlanPage.vue')
    const script = ts.createSourceFile('page.ts',parse(page).descriptor.scriptSetup.content,ts.ScriptTarget.Latest,true)
    const names = ['openSimplePreset','returnToProfessionalDraft','captureDraft','captureProgress','restoreDraft']
    const code = script.statements.filter(n=>ts.isFunctionDeclaration(n)&&names.includes(n.name?.text))
        .map(n=>n.getText(script)).join('\n')
    const body = ts.transpileModule(code,{compilerOptions:{target:ts.ScriptTarget.ES2020}}).outputText
    function calculator() {
        const {gear,inventory} = setup()
        const {ref,nextTick} = vue
        const current = ref('Xingqiu')
        const simpleTeamArtifactIds = ref([]), previousProfessional = vue.shallowRef()
        const bindings = {
            ...gear, previousProfessional, simpleTeamArtifactIds, nextTick, current,
            accountStore:{currentAccountId:ref(1)}, calculationState:{accounts:{}},
            simpleOwner:ref('synthetic'), route:{name:'calculate'}, calculatorMode:ref('simple'),
            optimizationResults:ref([]), optimizationResultIndex:ref(0), preOptimizationIds:ref(null),
            miscCurrentPresetName:ref(null), filteredKumiIds:ref([]), restoredTeamContext:ref(null),
            frozenRerun:ref(null), artifactStore:{getArtifact:id=>inventory.value.get(id)},
            snapshotEquipment:items=>JSON.parse(JSON.stringify(items)),
            getPresetItem:()=>({character:{name:current.value},artifactIds:[...gear.artifactIds.value]}),
            usePreset(_,item) {
                current.value = item.character.name
                simpleTeamArtifactIds.value = []
                gear.artifactSnapshot.value = null
                gear.artifactIds.value = [...item.artifactIds]
            },
        }
        const methods = new Function(...Object.keys(bindings),
            'let restoringHistory = false;\n'+body+'\nreturn {'+names.join(',')+'}')(...Object.values(bindings))
        return {...methods,...bindings}
    }
    const a = calculator()
    a.previewArtifactSets(['wandererTroupe','wandererTroupe',null,null,null])
    a.openSimplePreset({character:{name:'HuTao'},artifactIds:[0,1,2,3,4]},a.actualArtifactItems.value,[15,32])
    const saved = JSON.parse(JSON.stringify(a.captureProgress()))
    const b = calculator()
    await b.restoreDraft(saved)
    assert.equal(b.current.value,'HuTao')
    assert.deepEqual(b.simpleTeamArtifactIds.value,[15,32])
    assert.equal(b.simulatingSets.value,false)
    await b.returnToProfessionalDraft()
    assert.equal(b.current.value,'Xingqiu')
    assert.deepEqual(b.simpleTeamArtifactIds.value,[])
    assert.deepEqual(b.artifactSetCount.value,{wandererTroupe:2,gladiatorFinale:3})
    assert.ok(!b.previousProfessional.value)
    b.restoreArtifactSets()
    assert.deepEqual(b.artifactSetCount.value,{gladiatorFinale:5})
})

test('删除原计算历史时保留两个草稿的穿戴，只解除对应的结果关联', ()=>{
    const data = new Map()
    const storage = {getItem:key=>data.get(key), setItem:(key,text)=>data.set(key,text)}
    const source = 'const localStorage = require("storage")\n'+read('src/store/single-calculation-draft.ts')
    const {singleDraftKey,detachDraftHistory} = load(source,{storage})
    const key = singleDraftKey(7)
    const first = {historyId:23,equipment:[{id:63}],previewSets:['wandererTroupe']}
    const current = {historyId:41,equipment:[{id:91}],previousProfessional:first}
    data.set(key,JSON.stringify({draft:current}))
    detachDraftHistory(7,[23])
    assert.deepEqual(JSON.parse(data.get(key)).draft,{...current,previousProfessional:{...first,historyId:null}})
    data.set(key,JSON.stringify({draft:first}))
    detachDraftHistory(7,[23])
    assert.deepEqual(JSON.parse(data.get(key)).draft,{...first,historyId:null})
})

test('同一账号多个 UID 的临时带入进度可独立恢复，重新开始及删除历史不影响其他草稿', ()=>{
    const data = new Map()
    const storage = {getItem:key=>data.get(key), setItem:(key,text)=>data.set(key,text), removeItem:key=>data.delete(key)}
    const source = 'const localStorage = require("storage")\n'+read('src/store/single-calculation-draft.ts')
    const {singleDraftKey,saveSingleDraft,readSingleDraft,discardSingleDraft,detachDraftHistory} = load(source,{storage})
    const old = {path:'/calculate',draft:{name:'普通预设',historyId:21}}
    const a = {path:'/calculate',draft:{name:'胡桃',historyId:37,previousProfessional:old.draft}}
    const b = {path:'/calculate',draft:{name:'甘雨',historyId:61,previousProfessional:{name:'安柏',historyId:null}}}
    data.set(singleDraftKey(7),JSON.stringify(old))
    assert.deepEqual(readSingleDraft(7,'first'),old)
    saveSingleDraft(7,'first',a)
    assert.equal(readSingleDraft(7,'second'),null)
    assert.equal(readSingleDraft(9,'first'),null)
    saveSingleDraft(7,'second',b)
    saveSingleDraft(9,'first',b)
    assert.deepEqual(readSingleDraft(7,'first'),a)
    assert.deepEqual(readSingleDraft(7,'second'),b)
    detachDraftHistory(7,[21,37])
    assert.equal(readSingleDraft(7,'first').draft.previousProfessional.historyId,null)
    assert.equal(readSingleDraft(7,'first').draft.historyId,null)
    discardSingleDraft(7,'first')
    assert.equal(readSingleDraft(7,'first'),null)
    assert.deepEqual(readSingleDraft(7,'second'),b)
    assert.deepEqual(readSingleDraft(9,'first'),b)
    saveSingleDraft(7,'second',old)
    assert.deepEqual(readSingleDraft(7,'second'),old)
    saveSingleDraft(7,'second',b)
    assert.deepEqual(readSingleDraft(7,'first'),old)
    assert.deepEqual([...data.keys()].sort(),[singleDraftKey(7),singleDraftKey(9)].sort())
})

test('同词条替换只改变预览套装，保留散件、空位、快照与原始库存', ()=>{
    const {gear,inventory} = setup()
    const original = JSON.stringify([...inventory.value])
    gear.removeArtifact(3)
    const real = gear.artifactItems.value
    const before = gear.artifactWasmFormat.value
    gear.previewArtifactSets(['ObsidianCodex','ObsidianCodex','ObsidianCodex',null,'ObsidianCodex'])
    assert.equal(gear.simulatingSets.value,true)
    assert.deepEqual(gear.artifactSetCount.value,{ObsidianCodex:4})
    assert.equal(gear.artifactItems.value[3],null)
    assert.deepEqual(gear.artifactWasmFormat.value,before.map(a=>({...a,set_name:'ObsidianCodex'})))
    assert.deepEqual(gear.artifactIds.value,[0,1,2,-1,4])
    gear.restoreArtifactSets()
    assert.deepEqual(gear.artifactItems.value,real)
    assert.equal(gear.simulatingSets.value,false)
    const frozen = {...real[0],setName:'emblemOfSeveredFate'}
    gear.artifactSnapshot.value = {0:frozen,1:real[1],2:real[2],4:real[4]}
    gear.previewArtifactSets(['wandererTroupe','wandererTroupe','gladiatorFinale',null,'gladiatorFinale'])
    assert.deepEqual(gear.artifactSetCount.value,{wandererTroupe:2,gladiatorFinale:2})
    gear.restoreArtifactSets()
    assert.deepEqual(gear.artifactItems.value[0],frozen)
    assert.equal(JSON.stringify([...inventory.value]),original)
})

const binary = process.env.KUUTAR_NATIVE_BIN
test('原生单人预览按替换后的套装件数计算，复原后伤害一致', {skip:!binary}, async ()=>{
    const {gear} = setup()
    const {character,weapon,skill} = JSON.parse(read('docs/specs/native-rust-kernel/baseline/observations.json')).branches[3]
    const calc = createSingleCalculator(job=>JSON.parse(execFileSync(binary,{input:JSON.stringify(job)})))
    const hit = async ()=> (await calc.analysis({character,weapon,skill,buffs:[],artifacts:gear.artifactWasmFormat.value},'None')).nativeResults.vaporize
    const before = await hit()
    gear.previewArtifactSets(['wandererTroupe','wandererTroupe','gladiatorFinale','gladiatorFinale','gladiatorFinale'])
    const after = await hit()
    assert.equal(after.panel.elemental_mastery,80)
    assert.equal(after.panel.atk,before.panel.atk)
    assert.ok(Math.abs(after.vaporize.expectation / before.vaporize.expectation - (1 + 25*80/(9*1480))) < 1e-10)
    gear.restoreArtifactSets()
    assert.deepEqual((await hit()).vaporize, before.vaporize)
})

test('替换弹窗可整套选择再保留散件，取消不提交，换真实装备时清除对应模拟', async t=>{
    const {gear} = setup()
    const compile = (filename, imports) => {
        const {descriptor} = parse(read(filename),{filename})
        const {content} = compileScript(descriptor,{id:'gear',inlineTemplate:true})
        return load(content,{vue,...imports}).default
    }
    const {h,nextTick} = vue
    const i18n = {useI18n:()=>({ta:String,t:(_,key)=>key})}
    const select = compile('src/components/select/SelectArtifactSet.vue',{
        '@/components/ui/UiSelect.vue':{default:({modelValue,options,...props})=>h('select',{
            value:modelValue,onChange:event=>props['onUpdate:modelValue'](event.target.value),
        },options.map(o=>h('option',{value:o.value},o.label)))},
        '@/components/ui/UiMultiSelect.vue':{}, '@asset/artifacts':{artifactsData},
        '@util/utils':{getArtifactThumbnailURL:String}, '@/i18n/i18n':i18n,
    })
    const component = compile('src/pages/NewArtifactPlanPage/ArtifactSetReplacement.vue',{
        '@/components/ui/UiButton.vue':{default:'button'},
        '@/components/ui/UiDialog.vue':{default:({modelValue},{slots})=>modelValue ? h('section',[slots.default(),slots.footer()]) : null},
        '@/components/select/SelectArtifactSet.vue':{default:select},
        '@/assets/artifacts':{artifactsData}, '@/i18n/i18n':i18n,
    })
    const root = document.querySelector('main')
    const app = vue.createApp({render:()=>h(component,{items:gear.artifactItems.value,
        active:gear.simulatingSets.value,onApply:gear.previewArtifactSets,onRestore:gear.restoreArtifactSets})})
    app.mount(root)
    t.after(()=>app.unmount())
    const click = async label=>{
        const button = [...root.querySelectorAll('button')].find(b=>b.textContent.includes(label))
        assert.ok(button && !button.disabled,label)
        button.click()
        await nextTick()
    }
    const choose = async (index,set)=>{
        const picker = root.querySelectorAll('select')[index]
        picker.value = set
        picker.dispatchEvent(new window.Event('change'))
        await nextTick()
    }
    await click('同词条替换')
    assert.equal(root.querySelectorAll('select').length,6)
    const pickers = root.querySelectorAll('select')
    assert.equal(pickers[0].querySelector('option[value=prayersForWisdom]'),null)
    assert.ok(pickers[5].querySelector('option[value=prayersForWisdom]'))
    await choose(0,'wandererTroupe')
    await click('取消')
    assert.equal(gear.simulatingSets.value,false)
    await click('同词条替换')
    await choose(0,'wandererTroupe')
    await choose(4,'gladiatorFinale')
    await click('应用模拟')
    assert.deepEqual(gear.artifactSetCount.value,{wandererTroupe:4,gladiatorFinale:1})
    gear.removeArtifact(0)
    gear.setArtifact(0,0)
    assert.deepEqual(gear.artifactSetCount.value,{wandererTroupe:3,gladiatorFinale:2})
    await click('还原套装')
    assert.equal(gear.simulatingSets.value,false)
    gear.previewArtifactSets(Array(5).fill('wandererTroupe'))
    gear.artifactIds.value = [0,1,-1,-1,-1]
    assert.deepEqual(gear.artifactSetCount.value,{gladiatorFinale:2})
    gear.clearArtifacts()
    await nextTick()
    assert.equal(root.querySelector('button').disabled,true)
})
