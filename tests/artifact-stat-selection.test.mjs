import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import test from 'node:test'
import {runInNewContext} from 'node:vm'
import {compileScript, parse} from '@vue/compiler-sfc'
import ts from 'typescript'
import * as vue from 'vue'

test('词条分析取消、重选和全选后只合计当前勾选的词条', async () => {
    const file = new URL('../src/components/display/ArtifactsSetStatistics/ArtifactsSetStatistics.vue', import.meta.url)
    const {descriptor} = parse(readFileSync(file, 'utf8'))
    const script = compileScript(descriptor, {id:'stats'})
    const {outputText} = ts.transpileModule(script.content, {compilerOptions:{
        module:ts.ModuleKind.CommonJS, target:ts.ScriptTarget.ES2020,
    }})
    const artifacts = vue.ref(new Map([[1, {star:5, normalTags:[
        {name:'criticalDamage', value:12.551}, {name:'attackPercentage', value:3.638},
        {name:'defendStatic', value:1.5},
    ]}]]))
    const modules = {
        vue, 'echarts/core':{use() {}},
        '@/utils/artifacts':{howManyUpgradeCount:() => [1, 1]},
        '@/constants/artifact':{artifactTags:{criticalDamage:{}, attackPercentage:{}, defendStatic:{}},
            artifactEff:{5:{criticalDamage:[0,0,0,1], attackPercentage:[0,0,0,1], defendStatic:[0,0,0,1]}}},
        '@/store/pinia/artifact':{useArtifactStore:() => ({artifacts})},
        '@/i18n/i18n':{useI18n:() => ({t:(_, name) => name})},
    }
    const exports = {}
    runInNewContext(outputText, {...vue, exports, require:name => modules[name] ?? {}})
    const view = exports.default.setup({artifactIds:[1]}, {expose(){}})
    const [crit, atk] = view.rows.value
    const slices = () => view.chartOptionForEChart.value.series[0].data
    const values = () => Array.from(slices(), slice => slice.value)
    const tooltip = view.chartOptionForEChart.value.tooltip
    for (const name of ['暴击率', '暴击伤害']) {
        assert.equal(tooltip.formatter({name, value: 3.2, percent: 48}), `${name} 3.2/48%`)
    }
    assert.deepEqual(values(), [1.5, 3.638, 12.551])
    view.selectRow(crit, true)
    assert.deepEqual(values(), [12.551])
    view.selectRow(atk, true)
    assert.deepEqual(values(), [3.638, 12.551])
    view.selectRow(atk, false)
    view.selectRow(crit, false)
    assert.deepEqual(values(), [1.5, 3.638, 12.551])
    assert.equal(view.selectedEff.value, 0)
    view.selectRow(atk, true)
    view.selectRow(atk, false)
    view.selectRow(atk, true)
    view.selectRow(atk, true)
    assert.equal(view.selectionState.value, 'indeterminate')
    assert.deepEqual(values(), [3.638])
    assert.equal(view.selectedEff.value.toFixed(1), '3.6')
    view.toggleAllRows()
    assert.equal(view.selectionState.value, true)
    assert.deepEqual(values(), [1.5, 3.638, 12.551])
    assert.equal(view.selectedEff.value.toFixed(1), '17.7')
    view.toggleAllRows()
    assert.equal(view.selectedEff.value, 0)
    view.toggleAllRows()
    view.selectRow(crit, false)
    assert.deepEqual(values(), [1.5, 3.638])
    assert.equal(view.selectedEff.value.toFixed(1), '5.1')
    artifacts.value.clear()
    await vue.nextTick()
    assert.equal(slices().length, 0)
    assert.equal(view.selectedEff.value, 0)
})
