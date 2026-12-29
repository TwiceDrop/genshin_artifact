import assert from 'node:assert/strict'
import test from 'node:test'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import vm from 'node:vm'
import { damageAnalysisEnvironment } from './helpers/damage-analysis-environment.mjs'
import * as reactions from '../src/algorithms/reaction-labels.mjs'
import * as stellar from '../src/algorithms/stellar-detail.mjs'
import * as native from '../src/native/analysis.mjs'
import { createSingleCalculator } from '../src/native/single.mjs'

const binary = process.env.KUUTAR_NATIVE_BIN
const file = readFileSync(new URL('../src/components/display/DamageAnalysis/DamageAnalysis.vue', import.meta.url), 'utf8')
const script = file.match(/<script>([\s\S]*?)<\/script>/)[1].replace(/^import .*$/mg,'').replace('export default','globalThis.component =')
const env = {...damageAnalysisEnvironment, ...reactions, ...stellar, ...native, LEVEL_MULTIPLIER: []}
vm.runInNewContext(script, env)
function dialog(analysis, characterName) {
    const state = {...env.component.data(), characterName, enemyConfig: {dendro_res: 0.1}}
    for (const [key, fn] of Object.entries(env.component.methods)) state[key] = fn.bind(state)
    for (const [key, fn] of Object.entries(env.component.computed)) Object.defineProperty(state,key,{get:()=>fn.call(state)})
    state.setValue(analysis)
    return state
}

test('原生结果分支实际渲染月反应明细', () => {
    assert.match(file.split('<template v-else>')[0], /<lunar-damage-detail[^>]+selectedLunar/)
    const analysis = native.nativeAnalysis({
        kind:'direct', element:'Dendro', panel:{recipient:'Nefer'},
        direct_moonbloom:{non_critical:3000, critical:4500, expectation:3750},
        detail:{ratio:1, enemy_resistance:0, sources:{
            elemental_mastery:{Nefer:500, ElementalMastery:500},
            critical:{base:0.5}, critical_damage:{base:0.5},
        }},
    })
    const state = dialog(analysis, 'Nefer')
    assert.equal(state.lunarPreview.recomposed.expectation, 3750)
    state.selectedLunar.groups.scaling.rows[1].checked = false
    assert.equal(state.lunarPreview.result.expectation, 1375)
    state.setValue(native.nativeAnalysis({kind:'damage', normal:{expectation:20}}))
    assert.equal(state.selectedLunar, undefined)
})

for (const [name, indices, params] of [
    ['Nefer', [11,12,13,16,17], {veil_stacks: 4, full_moon:true, c4_shadow_dance_active:true}],
    ['Columbina', [4,11], {gravity_type:2, c4_active:true, c6_active:true}],
    ['Lauma', [9,10], {talent1_active:true, talent2_mode:2, skill_res_minus_active:true, pale_hymn_active:true, grass_count:1}],
]) test(name + ' 单人技能预览保留月绽放来源、乘区和编辑重算', {skip: !binary}, async () => {
    const calc = createSingleCalculator(job => JSON.parse(execFileSync(binary, {input:JSON.stringify(job)})))
    const input = {
        character:{name, level:90, ascend:false, constellation:6, skill1:9, skill2:9, skill3:9, params:{[name]:params}},
        weapon:{name:'ApprenticesNotes', level:90, ascend:false, refine:1, params:'NoConfig'},
        artifacts:[], buffs:[{name:'ElementalMastery', config:{ElementalMastery:{value:500}}}],
    }
    const skills = indices.map(index=>({index, config:'NoConfig'}))
    const preview = await calc.preview(input, skills, 'None')
    for (const skill of skills) {
        const row = preview.hits.get(skill.index)
        assert.equal(row.error, '')
        for (const analysis of [row.value, await calc.analysis({...input, skill}, 'None')]) {
            const state = dialog(analysis,name)
            assert.equal(state.damageType,'direct_moonbloom')
            assert.ok(state.selectedLunar)
            const {groups} = state.selectedLunar
            const em = (groups.em ?? groups.scaling).rows.find(r => r.value === 500)
            assert.ok(em)
            assert.ok(groups.ratio.rows.length)
            for (const key of ['expectation','critical','non_critical']) {
                const expected = analysis.direct_moonbloom[key]
                assert.ok(Math.abs(state.lunarPreview.recomposed[key] - expected) < 1e-7, name + skill.index + key)
            }
            em.checked = false
            assert.ok(state.lunarPreview.result.expectation < analysis.direct_moonbloom.expectation)
        }
    }
})

const tables = JSON.parse(readFileSync(new URL('../kuutar_core/src/skills/tables.json', import.meta.url)))
test('原生月曜和星烁明细使用对应乘区，切换技能时清除上一击的编辑状态', () => {
    assert.match(file.split('<template v-else>')[0], /<stellar-damage-detail[^>]+selectedStellarDetail/)
    const state = dialog(native.nativeAnalysis({kind:'damage', normal:{expectation:1}}), 'Flins')
    for (const [key, recipient, element, expected] of [
        ['direct_moonelectro','Flins','Electro',3000],
        ['direct_mooncrystallize','Zibai','Geo',800],
        ['direct_stellarswirl','Sandrone','Cryo',1000],
        ['direct_stellarconduct','Cyno','Electro',1400],
    ]) {
        state.setValue(native.nativeAnalysis({
            kind:'direct', element, panel:{recipient}, [key]:{expectation:expected},
            detail:{ratio:1, coefficient:1, enemy_resistance:0,
                sources:{atk:{base:1000}, def:{base:500}, elemental_mastery:{}, base_multiplier:{field:0.4}}},
        }))
        const lunar = key.startsWith('direct_moon')
        assert.equal(Boolean(state.selectedLunar),lunar)
        assert.equal(Boolean(state.selectedStellarDetail),!lunar)
        const ratio = lunar ? state.selectedLunar.groups.ratio.rows : state.selectedStellarDetail.ratio
        ratio[0].value = 2
        assert.equal(state.selectedActualResult.expectation,2*expected)
    }
})
const samples = JSON.parse(readFileSync(new URL('../docs/specs/native-rust-kernel/baseline/observations.json', import.meta.url))).branches
const config = (name, fields) => fields.length ? {[name]:Object.fromEntries(fields.map(f=>[f.name,f.value]))} : 'NoConfig'
for (const [name, weapon] of Object.entries({
    Flins:'BeginnersProtector', Ineffa:'BeginnersProtector', Columbina:'ApprenticesNotes',
    Zibai:'DullBlade', Linnea:'HuntersBow', Cyno:'BeginnersProtector', Wriothesley:'ApprenticesNotes',
    Sandrone:null, YumemizukiMizuki:null,
})) test(name + ' 原生直伤乘区、来源和重算', {skip: !binary}, async () => {
    const calc = createSingleCalculator(job=>JSON.parse(execFileSync(binary,{input:JSON.stringify(job)})))
    const table = tables[name]
    const sample = samples.findLast(s=>s.character.name===name)
    const input = {
        character:sample?.character ?? {name,level:90,ascend:false,constellation:6,skill1:9,skill2:9,skill3:9,params:config(name,table.params)},
        weapon:sample?.weapon ?? {name:weapon,level:90,ascend:false,refine:1,params:'NoConfig'},
        artifacts:[], buffs:[
            {name:'ElementalMastery',config:{ElementalMastery:{value:500}}},
            {name:'ExtraDmgMoonReaction',config:{ExtraDmgMoonReaction:{value:480}}},
            {name:'ExtraDmgStellarReaction',config:{ExtraDmgStellarReaction:{value:720}}},
            {name:'StellarConductDamageMultiplier',config:{StellarConductDamageMultiplier:{p:135}}},
            {name:'FinalDamageMultiplier',config:{FinalDamageMultiplier:{p:120}}},
        ],
    }
    const indices = table ? table.rows.filter(r=>r.direct).map(r=>r.index) : name==='Sandrone' ? [5,18] : [14,15]
    const skills = indices.map(index=>({index,config:sample?.skill.config ?? config(name,table.options)}))
    const preview = await calc.preview(input,skills,'None')
    for (const {index} of skills) {
        const row = preview.hits.get(index)
        assert.equal(row.error,'')
        const state = dialog(row.value,name)
        const key = state.damageType
        const lunar = key.startsWith('direct_moon')
        assert.ok(lunar ? state.selectedLunar : state.selectedStellarDetail, name+index+key)
        const summary = () => Object.fromEntries(state.stageFields.map(({label,value})=>[label,value]))
        const trace = row.value.nativeResults[key].detail
        const terms = trace.modifiers ?? trace
        const percent = value => value.toLocaleString('zh-CN',{style:'percent',maximumFractionDigits:4})
        const initial = summary()
        assert.equal(initial['暴击率'],percent(Math.min(1,Math.max(0,terms.critical_rate))))
        assert.equal(initial['暴击伤害'],percent(terms.critical_damage))
        assert.equal(initial['反应增伤'],percent(terms.reaction_bonus))
        assert.equal(initial['独立乘区'],'1.2')
        assert.ok(!('防御乘区' in initial) && !('增幅反应' in initial))
        const final = lunar ? state.selectedLunar.groups.finalMultiplier.rows : state.selectedStellarDetail.final_multiplier
        assert.equal(final.length,1)
        const actual = lunar ? state.lunarPreview.recomposed : state.selectedActualResult
        for (const field of ['critical','non_critical','expectation']) {
            const expected = row.value[key][field]
            assert.ok(Math.abs(actual[field]-expected)<1e-7, name+index+' '+field+' '+actual[field]+' vs '+expected)
        }
        final[0].checked = false
        assert.equal(summary()['独立乘区'],'1')
        assert.ok(Math.abs(state.selectedActualResult.expectation * 1.2 - actual.expectation) < 1e-7)
        final[0].checked = true
        const em = lunar ? (state.selectedLunar.groups.em ?? state.selectedLunar.groups.scaling).rows : state.selectedStellarDetail.mastery
        const buff = em.find(r=>r.value===500)
        assert.ok(buff)
        buff.checked=false
        assert.notEqual(summary()['元素精通增伤'],initial['元素精通增伤'])
        assert.ok(state.selectedActualResult.expectation < actual.expectation)
    }
})
