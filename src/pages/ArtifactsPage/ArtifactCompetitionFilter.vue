<script setup>
import { computed, ref, watch } from 'vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import ArtifactFilterPresets from './ArtifactFilterPresets.vue'
import CompetitionSettings from './CompetitionSettings.vue'
import { options, metrics, probabilities, scopes, modes } from './artifact-competition'

const props = defineProps({ initial:Object, onlyHighLevel:Boolean, settings:Object, stock:Array, profilesFor:Function })
const emit = defineEmits(['apply'])
const presets = ref(null)
const blank = () => ({ unfinished:false, sort:'', desc:false, reserve:'', weak:false, none:false, shortage:false,
    ...Object.fromEntries(Object.keys(metrics).map(k => [k,null])) })
const choices = computed(() => [
    {
        label:'看当前前 3 名',
        note:'选全部角色时，任一流派符合就会显示，所以结果可能超过 3 件。同分并列。',
        explanation:'按角色和流派分别比较。比这件当前评分高的同部位满级装备最多有 2 件。',
        values:{ ...blank(), rank:3, sort:'rank' },
    },
    {
        label:'找强化潜力',
        explanation:'只看未满级装备，按强化到 +20 后进入前 ' + draft.value.keep + ' 名的概率从高到低排列。',
        hint:props.onlyHighLevel ? 'level' : '', summary:'仅未满级 · 进入前 ' + draft.value.keep + ' 名的概率 ↓',
        values:{ ...blank(), unfinished:true, sort:'topN', desc:true },
    },
    {
        label:'找空闲替代',
        explanation:'找出已有备用件的圣遗物。备用件必须是没人穿的同部位满级装备，评分至少和它一样高。',
        hint:'replacement', summary:'空闲替代至少 1 件',
        values:{ ...blank(), freeReplacements:1 },
    },
])
const quick = [
    { key:'rank', label:'当前排名', values:[1,3,5,10], caption:n => n === 1 ? '第 1 名' : '前 ' + n + ' 名' },
    { key:'chance', label:'达标概率', values:[30,50,80], caption:n => n + '% 起' },
].map(field => ({
    ...field, options:[{value:'any',label:'不限'}, ...field.values.map(n => ({value:String(n),label:field.caption(n)})),
        {value:'custom',label:'自定义'}],
}))
const reserves = options({'':'不限',short:'不足',extra:'富余'})
const directions = options({asc:'升序',desc:'降序'})
const groups = [
    { title:'排名', keys:['setRank','offRank','expectedRank','bestRank'], prefix:'前',unit:'名' },
    { title:'强化概率', keys:['beatBest','topN'], prefix:'至少',unit:'%' },
    { title:'替代装备', keys:['dominant','freeDominant','freeReplacements'], prefix:'至少',unit:'件' },
]
const labels = computed(() => ({
    ...metrics, topN:'进入前 ' + draft.value.keep + ' 名的概率',
    shortage:'前 ' + draft.value.keep + ' 件储备不足', none:'所有适配角色均无法达标', weak:'最佳强化仍未达标',
}))
const flags = ['shortage','none','weak']
const sorts = computed(() => options({ '':'默认排序', ...labels.value, gap:'储备差额' }))
const structuredClonePlain = value => JSON.parse(JSON.stringify(value))
const draft = ref(structuredClonePlain(props.settings))
const limits = ref(props.initial ? structuredClonePlain(props.initial) : { ...blank(), name:'' })
const roleNames = computed(() => new Set(draft.value ? props.profilesFor(draft.value).map(p => p.name) : []))
watch(roleNames, names => {
    if (draft.value && limits.value.name && !names.has(limits.value.name)) limits.value.name = ''
})
const custom = ref({})
function choose(values) {
    limits.value = { ...values, name:limits.value.name }
    custom.value = {}
}
const activeCount = computed(() => flags.filter(k => limits.value[k]).length +
    groups.reduce((n,g) => n + g.keys.filter(k => limits.value[k] != null).length,0))
function selectLimit(key, value) {
    custom.value[key] = value === 'custom'
    if (!custom.value[key]) limits.value[key] = value === 'any' ? null : Number(value)
}
for (const {key,values} of quick) {
    const value = limits.value[key]
    custom.value[key] = value != null && !values.includes(value)
}
function apply() {
    emit('apply', limits.value, presets.value.selected?.label ?? '自定义', draft.value)
}
defineExpose({ apply })
</script>
<template>
    <div class="competition-limits">
        <ArtifactFilterPresets ref="presets" :choices="choices" :filter="limits" :role-names="roleNames"
            @role="limits.name = $event" @choose="choose">
            <UiCheckbox v-model="limits.unfinished">仅未满级</UiCheckbox>
            <div v-for="field in quick" :key="field.key" class="line">
                <span>{{ field.label }}</span>
                <UiSegmentedControl :label="field.label" :options="field.options"
                    :model-value="custom[field.key] ? 'custom' : String(limits[field.key] ?? 'any')"
                    @update:model-value="selectLimit(field.key,$event)" />
                <label v-if="custom[field.key]" class="custom-limit">
                    {{ field.key === 'rank' ? '前' : '至少' }}
                    <UiNumberInput v-model="limits[field.key]" allow-empty :min="0" :max="field.key === 'chance' ? 100 : undefined"
                        :step="1" :precision="2" placeholder="不限" />
                    {{ field.key === 'rank' ? '名' : '%' }}
                </label>
            </div>
            <div class="line">
                <span>空闲储备</span>
                <UiSegmentedControl v-model="limits.reserve" label="空闲储备" :options="reserves" />
            </div>
            <div class="line">
                <span>排序方式</span>
                <div class="sort">
                    <UiSelect v-model="limits.sort" label="竞争排序" :options="sorts" />
                    <UiSegmentedControl v-if="limits.sort" label="排序方向" :options="directions"
                        :model-value="limits.desc ? 'desc' : 'asc'" @update:model-value="limits.desc = $event === 'desc'" />
                </div>
            </div>
            <div class="sections">
                <details class="more-section">
                    <summary>更多条件 <b v-if="activeCount">{{ activeCount }}</b><i-ep-arrow-down aria-hidden="true" /></summary>
                    <div class="more">
                        <div v-for="group in groups" :key="group.title" class="group">
                            <strong>{{ group.title }}</strong>
                            <label v-for="k in group.keys" :key="k">
                                {{ labels[k] }}
                                <span class="threshold">{{ group.prefix }}
                                    <UiNumberInput v-model="limits[k]" allow-empty :min="0" :max="probabilities.includes(k) ? 100 : undefined"
                                        :step="1" :precision="2" placeholder="不限" />
                                    {{ group.unit }}
                                </span>
                            </label>
                        </div>
                        <div class="flags">
                            <UiCheckbox v-for="k in flags" :key="k" v-model="limits[k]">{{ labels[k] }}</UiCheckbox>
                        </div>
                    </div>
                </details>
                <details class="settings-section">
                    <summary>竞争设置
                        <span v-if="limits.reserve">空闲储备规则 · {{ draft.rules.length ? draft.rules.length + ' 条' : '未设置' }}</span>
                        <span v-else>{{ scopes[draft.scope] }} · {{ modes[draft.mode] }} · 前 {{ draft.keep }} 件</span>
                        <i-ep-arrow-down aria-hidden="true" />
                    </summary>
                    <CompetitionSettings :draft="draft" :items="stock" />
                </details>
            </div>
        </ArtifactFilterPresets>
    </div>
</template>
<style scoped>
.competition-limits,.line,.more,.group,.flags { display:grid; grid-template-columns:minmax(0,1fr); gap:12px; }
.competition-limits { font-size:13px; }
.line { grid-template-columns:78px minmax(0,1fr); align-items:center; }
.line :deep(.ui-segment) { flex:1 1 0; padding-inline:0; white-space:nowrap; }
.line :deep(.ui-segment[data-state="checked"]:hover) { background:var(--cx-gold); color:var(--cx-gold-on); }
.sort,.threshold,.custom-limit,summary,.group label { display:flex; align-items:center; gap:8px; }
.sort :deep(.select-trigger) { flex:1; min-width:0; min-height:38px; }
.sort :deep(.ui-segmented) { flex:none; width:128px; }
.custom-limit { grid-column:2; }
.custom-limit { justify-content:flex-end; }
.sections { margin-top:4px; border-bottom:1px solid var(--cx-step-2); }
.sections > details { border-top:1px solid var(--cx-step-2); }
summary { min-height:44px; cursor:pointer; list-style:none; }
summary::-webkit-details-marker { display:none; }
summary b { background:var(--cx-picked); color:var(--cx-gold); padding:1px 7px; border-radius:8px; }
summary span { margin-left:auto; font-size:12px; color:var(--cx-dim); }
summary svg { flex:none; color:var(--cx-dim); }
.more-section summary svg { margin-left:auto; }
details[open] > summary svg { transform:rotate(180deg); }
.more,.competition-settings { padding:4px 0 16px; }
.more { gap:18px; }
.group { grid-template-columns:repeat(2,minmax(0,1fr)); gap:8px 20px; }
.group strong { grid-column:1/-1; }
.group label { justify-content:space-between; }
.threshold { color:var(--cx-dim); flex:none; gap:6px; }
.threshold :deep(input) { color:var(--cx-letter); width:76px; }
.flags { justify-items:start; }
@media(max-width:605px) {
    .line,.group { grid-template-columns:minmax(0,1fr); gap:7px; }
    .line :deep(.ui-segment) { font-size:12px; min-height:34px; }
    .custom-limit { grid-column:1; }
    .sort :deep(.ui-segmented) { width:100px; }
}
@media(max-width:360px) {
    .line :deep(.ui-segmented) { gap:1px; }
    summary span { font-size:11px; }
}
</style>
