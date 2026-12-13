<script setup>
import { computed, inject, ref } from 'vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'
import ArtifactFilterPresets from './ArtifactFilterPresets.vue'
const props = defineProps({ initial:Object })
const emit = defineEmits(['apply'])
const catalog = inject('artifactMatch')
const presets = ref(null)
const fields = { count:'适配角色数', expected:'满级期望评分', max:'理论最高评分', chance:'达标概率' }
const criteria = () => ({ set:'', none:false, effective:0, upgrades:0,
    ...Object.fromEntries(Object.keys(fields).map(key => [key,0])) })
const choices = [
    { label:'找能用的', values:criteria() },
    { label:'凑套装', summary:'套装部件', values:{ ...criteria(), set:'set' } },
    { label:'找散件', summary:'散件', values:{ ...criteria(), set:'off' } },
    { label:'多人能用', summary:'至少 3 名角色', values:{ ...criteria(), count:3 } },
]
const draft = ref({ ...criteria(), ...props.initial })
const activeFields = computed(() => Object.keys(fields).filter(key => draft.value[key] > 0).length)
const sets = [{ value:'', label:'不限' },{ value:'set', label:'套装部件' },{ value:'off', label:'散件' }]
const minimums = (limit, unit) => Array.from({length:limit+1}, (_,n) => ({
    value:String(n), label:n === 0 ? '不限' : n + ' ' + unit + (n === limit ? '' : '起'),
}))
const quickFilters = [
    { key:'effective', label:'有效副词条', options:minimums(4,'条') },
    { key:'upgrades', label:'有效强化', options:minimums(5,'次') },
]
const styles = computed(() => [{ value:'', label:'全部流派' }, ...catalog.profiles.filter(p => p.name === draft.value.name)
    .map(p => ({ value:p.id, label:p.style, group:p.preset ? '我的预设' : p.custom ? '自定义流派' : '内置流派' }))])
const disabled = computed(() => !draft.value.none && !!draft.value.name && styles.value.length === 1)
function apply() {
    emit('apply', draft.value, draft.value.none ? '暂未找到适配角色' : presets.value.selected?.label ?? '自定义')
}
defineExpose({ apply, disabled })
</script>
<template>
    <div class="match-filter">
        <ArtifactFilterPresets ref="presets" :choices="choices" :filter="draft" :disabled="draft.none"
            @choose="Object.assign(draft,$event)" @role="draft.name = $event; draft.style = ''">
            <template #style>
                <UiSelect v-if="!draft.name || styles.length > 1" v-model="draft.style"
                    label="培养流派" :disabled="!draft.name" :options="styles" />
                <span v-else class="pending">待完善</span>
            </template>
            <template v-if="!draft.none">
                <div class="quick">
                    <div class="line">
                        <span>套装搭配</span>
                        <UiSegmentedControl v-model="draft.set" label="套装搭配" :options="sets" />
                    </div>
                    <div v-for="f in quickFilters" :key="f.key" class="line">
                        <span>{{ f.label }}</span>
                        <UiSegmentedControl :model-value="String(draft[f.key])" :label="f.label" :options="f.options"
                            @update:model-value="draft[f.key] = Number($event)" />
                    </div>
                </div>
                <details class="extra">
                    <summary>更多条件 <b v-if="activeFields">{{ activeFields }}</b><i-ep-arrow-down aria-hidden="true" /></summary>
                    <div class="numbers">
                        <label v-for="(label,key) in fields" :key="key">
                            <span>{{ label }}{{ key === 'chance' ? ' (%)' : '' }}</span>
                            <span class="minimum">至少
                                <UiNumberInput :model-value="draft[key] || null" :min="0" :step="key === 'count' ? 1 : 'any'"
                                    allow-empty placeholder="不限" @update:model-value="draft[key] = $event ?? 0" />
                            </span>
                        </label>
                    </div>
                </details>
            </template>
            <UiCheckbox v-model="draft.none">暂未找到适配角色</UiCheckbox>
        </ArtifactFilterPresets>
    </div>
</template>
<style scoped>
.match-filter, .quick, .numbers, .line { display:grid; grid-template-columns:minmax(0,1fr); }
.match-filter { gap:16px; font-size:13px; }
.numbers { grid-template-columns:repeat(2,minmax(0,1fr)); gap:12px 18px; }
.pending { align-self:center; color:var(--cx-dim); }
.quick { gap:10px; }
.line { grid-template-columns:88px minmax(0,1fr); align-items:center; gap:10px; }
.line :deep(.ui-segment) { flex:1 1 0; padding-inline:0; white-space:nowrap; }
.line :deep(.ui-segment[data-state="checked"]:hover) { background:var(--cx-gold); color:var(--cx-gold-on); }
.extra { border-block:1px solid var(--cx-step-2); }
summary { display:flex; align-items:center; gap:8px; min-height:42px; cursor:pointer; list-style:none; }
summary::-webkit-details-marker { display:none; }
summary b { background:var(--cx-picked); color:var(--cx-gold); padding:1px 7px; border-radius:8px; }
summary svg { margin-left:auto; color:var(--cx-dim); }
.extra[open] summary svg { transform:rotate(180deg); }
.numbers { padding:2px 0 14px; }
.numbers label,.minimum { display:flex; gap:8px; align-items:center; }
.numbers label { justify-content:space-between; }
.minimum { color:var(--cx-dim); }
.minimum :deep(input) { color:var(--cx-letter); }
@media(max-width:565px) {
    .line,.numbers { grid-template-columns:minmax(0,1fr); gap:7px; }
    .quick { gap:14px; }
    .match-filter { gap:12px; }
    .extra summary { min-height:38px; }
    .line :deep(.ui-segment) { font-size:12px; min-height:34px; }
}
@media(max-width:349px) {
    .line :deep(.ui-segmented) { gap:1px; }
}
</style>
