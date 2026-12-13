<template>
    <div class="potential">
        <div v-if="!analysis" ref="tabsEl" class="analysis-tabs" role="group" aria-label="分析项目">
            <UiButton v-for="entry in tabs" :key="entry.value" :aria-expanded="tab === entry.value"
                :variant="tab === entry.value ? 'primary' : 'outline'" @click="toggle(entry.value)">
                <i-ep-user v-if="entry.value === 'match'" aria-hidden="true" />
                <i-ep-trend-charts v-else-if="entry.value === 'potential'" aria-hidden="true" />
                <i-ep-trophy v-else aria-hidden="true" />
                {{ entry.label }}
            </UiButton>
        </div>
        <div class="deep-action"><ArtifactDepth :key="item.id" :item="item" /></div>
        <ArtifactMatches v-if="tab === 'match'" :key="item.id" :item="item" />
        <ArtifactCompetition v-else-if="tab === 'competition'" :key="item.id" :item="item" />
        <template v-else-if="tab === 'potential'">
            <div class="controls">
                <span v-if="result?.remaining" class="main-growth">{{ main[0] }} {{ main[1] }} → {{ fullMain }} (+20)</span>
                <UiSegmentedControl v-model="mode" label="评分方式" :options="modes" />
                <CharacterAvatarPicker v-if="mode === 'miao'" v-model="character" :options="characters"
                    title="评分角色" placeholder="选择评分角色" />
                <label class="target">目标评分 <UiNumberInput v-model="target" :min="0" :step="0.1" :precision="1" /></label>
            </div>
            <details v-if="mode === 'custom'">
                <summary>每次最高档得分</summary>
                <div class="weights">
                    <label v-for="(_, key) in weights" :key="key">{{ artifactTags[key].chs }}
                        <UiNumberInput v-model="weights[key]" :min="0" :step="0.1" :precision="1" />
                    </label>
                </div>
            </details>

            <div v-if="error" role="alert">{{ error }}</div>
            <progress v-else-if="busy" aria-label="强化潜力" />
            <template v-else-if="result">
                <div v-if="result.ambiguous" role="status">已按可能的强化记录加权</div>
                <div class="metrics">
                    <div class="mean">满级期望评分<b>{{ result.expected.toFixed(1) }}</b></div>
                    <div>当前评分<b>{{ result.current.toFixed(1) }}</b></div>
                    <div>理论最低<b>{{ result.min.toFixed(1) }}</b></div>
                    <div>理论最高<b>{{ result.max.toFixed(1) }}</b></div>
                    <div>剩余强化<b>{{ result.remaining }} 次</b></div>
                </div>
                <div class="charts">
                    <ScoreDistribution :result="result" />
                    <section>
                        <h3>满级达标概率</h3>
                        <div v-for="row in targets" :key="row.score" class="bar" :class="{ selected: row.score === target }">
                            <span>≥ {{ row.score }}</span>
                            <div><i :style="{width: row.probability * 100 + '%'}" /></div>
                            <b>{{ percent(row.probability) }}</b>
                        </div>
                    </section>
                </div>

                <section v-if="result.fourth.length">
                    <h3>第四词条出现概率</h3>
                    <div class="fourth">
                        <div v-for="row in result.fourth" :key="row.name">
                            <span>{{ artifactTags[row.name].chs }}</span><b>{{ percent(row.probability) }}</b>
                        </div>
                    </div>
                </section>

                <section v-if="result.remaining">
                    <h3>下一次强化 · +{{ result.nextLevel }}</h3>
                    <table>
                        <thead><tr><th>词条</th><th>概率</th><th>满级期望</th><th>满级范围</th><th>≥ {{ target }}</th></tr></thead>
                        <tbody>
                            <tr v-for="row in result.next" :key="row.name + row.increment">
                                <td>{{ artifactTags[row.name].chs }} <span>+{{ increment(row) }}</span></td>
                                <td>{{ percent(row.probability) }}</td>
                                <td><b>{{ row.expected.toFixed(1) }}</b></td>
                                <td>{{ row.min.toFixed(1) }}–{{ row.max.toFixed(1) }}</td>
                                <td>{{ percent(probabilityAtLeast(row.distribution, target)) }}</td>
                            </tr>
                        </tbody>
                    </table>
                </section>
            </template>
        </template>
    </div>
</template>

<script setup>
import ArtifactMatches from './ArtifactMatches.vue'
import ArtifactDepth from './ArtifactDepth.vue'
import ArtifactCompetition from './ArtifactCompetition.vue'
import ScoreDistribution from './ScoreDistribution.vue'
import { percent } from './score-percent'
import { computed, nextTick, onBeforeUnmount, reactive, ref, shallowRef, watch } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import CharacterAvatarPicker from '@/components/select/CharacterAvatarPicker.vue'
import { artifactTags } from '@/constants/artifact'
import { displayedTagParts } from '@/utils/artifacts'
import { createScoreWorkerClient } from '@/algorithms/artifact-score/worker-client.mjs'
import { maxRoll } from '@/algorithms/artifact-enhancement.mjs'
import { probabilityAtLeast } from '@/algorithms/artifact-potential.mjs'

const props = defineProps({ item: Object, characters: Array, initialCharacter: String, analysis: String })
const main = computed(() => displayedTagParts(props.item.mainTag.name, props.item.mainTag.value))
const fullMain = computed(() => displayedTagParts(result.value.mainTag.name, result.value.mainTag.value)[1])
const expanded = ref('')
const tab = computed(() => props.analysis || expanded.value)
const tabsEl = ref(null)
const tabs = [{ value:'match', label:'适配角色' }, { value:'potential', label:'强化潜力' }, { value:'competition', label:'仓库竞争力' }]
async function toggle(value) {
    expanded.value = tab.value === value ? '' : value
    await nextTick()
    if (tab.value) tabsEl.value.scrollIntoView({block:'start'})
}
const modes = [{ value: 'miao', label: '喵喵评分' }, { value: 'custom', label: '自定义' }]
const character = ref(props.initialCharacter)
const mode = ref(character.value ? 'miao' : 'custom')
const weights = reactive(Object.fromEntries(Object.keys(maxRoll).map(name =>
    [name, name === 'critical' || name === 'criticalDamage' ? 7.8 : 0])))
const target = ref(35)
const result = shallowRef(null)
const error = ref('')
const busy = ref(false)
const client = createScoreWorkerClient(() => new Worker(new URL('../../workers/artifact_potential.worker.js', import.meta.url)))
const request = computed(() => {
    if (tab.value !== 'potential' || (mode.value === 'miao' && !character.value)) return null
    const scoring = mode.value === 'custom' ? { weights } : { character: character.value }
    return JSON.parse(JSON.stringify({ item: props.item, mode: scoring }))
})
watch(request, async (input, _, onCleanup) => {
    result.value = null
    error.value = ''
    busy.value = !!input
    if (!input) return
    let active = true
    onCleanup(() => { active = false; client.cancel() })
    try {
        const output = await client.run(input)
        if (active) result.value = output
    } catch (cause) {
        if (active) {
            error.value = cause.message
            console.error('强化潜力', cause)
        }
    } finally {
        if (active) busy.value = false
    }
}, { immediate: true })
onBeforeUnmount(() => client.clear())

const targets = computed(() => [...new Set([25, 30, 35, 40, 45, target.value])].sort((a,b) => a - b)
    .map(score => ({ score, probability: probabilityAtLeast(result.value.distribution, score) })))
function increment(row) {
    return artifactTags[row.name].percentage ? (row.increment * 100).toFixed(2) + '%' : row.increment
}
</script>

<style scoped>
.deep-action {display:flex;justify-content:flex-end;margin-bottom:8px}
.analysis-tabs {
    display:grid;
    grid-template-columns:repeat(3,minmax(0,1fr));
    gap:8px;
    scroll-margin-top:4px;
}
.analysis-tabs button { min-height:44px; padding-inline:2px; }
.analysis-tabs svg { color:var(--cx-gold); width:17px; height:17px; }
.analysis-tabs button[aria-expanded=true] svg { color:inherit; }
@media(max-width:440px) {
    .analysis-tabs { gap:5px; }
    .analysis-tabs button { flex-direction:column; gap:5px; padding-block:9px; }
}
.potential {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
    color: var(--cx-letter);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
}
.controls, label { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
.target { margin-left: auto; }
.main-growth, summary, [role="status"] { color: var(--cx-gold); }
summary { cursor: pointer; font-weight: 600; }
.weights { display: grid; gap: 10px 16px; grid-template-columns: repeat(auto-fit, minmax(164px, 1fr)); margin-top: 10px; }
.weights label { justify-content: space-between; }
progress { width: 100%; accent-color: var(--cx-gold); }
[role="alert"] { color: var(--cx-up); }
.metrics {
    display: grid;
    grid-template-columns: 1.4fr repeat(4, 1fr);
    align-items: center;
    padding: 14px 0;
    color: var(--cx-dim);
    text-align: center;
    border-radius: 12px;
    background: var(--cx-step);
}
.metrics b { display: block; margin-top: 5px; color: var(--cx-letter); font-size: 19px; line-height: 28px; }
.metrics .mean b { color: var(--cx-gold); font-size: 26px; }
.metrics div + div { border-left: 1px solid var(--cx-step-2); }
h3 { font-size: 14px; margin: 0 0 10px; }
.charts { display: grid; gap: 20px 32px; grid-template-columns: 1fr 1fr; }
.bar { display: grid; grid-template-columns: 72px 1fr 64px; gap: 6px; align-items: center; min-height: 25px; }
.bar div, .bar i { height: 8px; border-radius: 5px; background: var(--cx-step-2); }
.bar i { display: block; background: var(--cx-teal); }
.bar b { text-align: right; }
.selected { color: var(--cx-gold); font-weight: bold; }
.selected i { background: var(--cx-gold); }
.fourth { display: grid; gap: 6px 18px; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); }
.fourth div { display: flex; justify-content: space-between; gap: 4px; padding-block: 4px; }
.fourth span, th, td span { color: var(--cx-dim); }
table { width: 100%; border-collapse: collapse; text-align: right; }
th, td { padding: 8px 4px; border-bottom: 1px solid var(--cx-step-2); }
th:first-child, td:first-child { text-align: left; }
td b { color: var(--cx-gold); }
tbody tr:hover { background: var(--cx-picked); }
@media (max-width: 650px) {
    .main-growth { flex-basis:100%; }
    .charts { grid-template-columns: 1fr; }
    .metrics { grid-template-columns: repeat(4, 1fr); font-size: 12px; }
    .metrics .mean { grid-column: 1 / -1; display: flex; justify-content: center; align-items: center; gap: 10px; margin-bottom: 12px; }
    .metrics .mean b { margin: 0; }
    .metrics div:nth-child(2) { border: none; }
    .metrics b { font-size: 16px; }
    .fourth { grid-template-columns: repeat(2, 1fr); gap: 4px 12px; font-size: 12px; }
    table { font-size: 12px; }
    th, td { padding: 6px 1px; }
    td span { display: block; }
}
@media (max-width: 380px) {
    .fourth { grid-template-columns: 1fr; }
    .target { margin-left: 0; }
    table { table-layout: fixed; overflow-wrap: anywhere; }
    th:first-child, th:nth-child(4) { width: 23%; }
}
</style>
