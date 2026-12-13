<script setup>
import { computed, inject, ref } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiMultiSelect from '@/components/ui/UiMultiSelect.vue'
import { artifactTags, mainStatMap } from '@/constants/artifact'
import { setOptions, labels, slots } from './artifact-matching'
import { mainChoices, weightKeys } from '@/algorithms/artifact-match-profiles.mjs'

const props = defineProps({ profile: Object, adding: Boolean })
const emit = defineEmits(['close','save'])
const catalog = inject('artifactMatch')
const source = props.profile
const draft = ref(JSON.parse(JSON.stringify(source)))
if (props.adding) {
    draft.value.style = ''
    draft.value.custom = true
    draft.value.off = true
    draft.value.target = source.target ?? 35
    draft.value.weights ??= Object.fromEntries(weightKeys.map(k => [k, 0]))
    draft.value.mains = draft.value.mains || mainChoices(source.elem, {}, '')
    draft.value.pairs = draft.value.pairs || []
    draft.value.conditions = {}
    for (const key of ['preset','filter','objective','options','minRecharge','minMastery']) delete draft.value[key]
}
const groups = { first: '首选', optional: '可选', conditional: '条件适用' }
const fields = { best: '推荐四件套', alternatives: '可选四件套', pairs: '2+2 套装池' }
const conflict = computed(() => catalog.profiles.some(p => p.name === source.name &&
    (props.adding || p.id !== source.id) && p.style === draft.value.style.trim()))
const valid = computed(() => weightKeys.slice(0,7).some(k => draft.value.weights[k] > 0))
function options(slot, key) {
    const others = Object.entries(draft.value.mains[slot]).flatMap(([k, values]) => k === key ? [] : values)
    return mainStatMap[slot].filter(tag => !others.includes(tag)).map(value => ({ value, label: artifactTags[value].chs }))
}
function save() {
    const data = draft.value
    data.style = data.style.trim()
    if (props.adding) {
        let index = 0
        do { data.id = JSON.stringify(['custom', source.name, index++]) } while (catalog.preferences.changes[data.id])
    }
    const patch = {}
    for (const key of ['style','target','best','alternatives','pairs','off','weights','mains']) {
        if (JSON.stringify(source[key]) !== JSON.stringify(data[key])) patch[key] = data[key]
    }
    if (patch.weights || props.adding) {
        patch.fixed = true
        patch.conditions = {}
    }
    const changes = catalog.preferences.changes
    catalog.save({ changes: { ...changes, [data.id]: { ...(props.adding ? data : changes[data.id]), ...patch } } })
    emit('save', data.id)
}
</script>
<template>
    <UiDialog :model-value="true" :title="source.name + (adding ? ' · 新增流派' : ' · 编辑流派')" width="750px" @update:model-value="emit('close')">
        <div class="profile-editor">
            <div class="line">
                <label>流派名称<UiInput v-model="draft.style" /></label>
                <label class="profile-target">目标评分<UiNumberInput v-model="draft.target" :min="0" :step=".1" :precision="1" /></label>
                <UiCheckbox v-model="draft.off">可用散件</UiCheckbox>
            </div>
            <span v-if="conflict" role="alert">流派名称已存在</span>
            <strong>评分权重</strong>
            <div class="weights">
                <label v-for="(title,key) in labels" :key="key">{{ title }}
                    <UiNumberInput v-model="draft.weights[key]" :min="0" :step="1" />
                </label>
            </div>
            <span v-if="!valid" role="alert">请选择有效词条</span>
            <strong>套装</strong>
            <div v-for="(title,key) in fields" :key="key" class="set">
                <span>{{ title }}</span><UiMultiSelect v-model="draft[key]" :label="title" :options="setOptions" />
            </div>
            <template v-for="(title,slot) in slots" :key="slot">
                <strong>{{ title }}</strong>
                <div class="groups">
                    <div v-for="(label,key) in groups" :key="key">
                        {{ label }}<UiMultiSelect v-model="draft.mains[slot][key]" :label="title + ' · ' + label" :options="options(slot,key)" />
                    </div>
                </div>
            </template>
        </div>
        <template #footer>
            <UiButton @click="emit('close')">取消</UiButton>
            <UiButton class="profile-save" variant="primary" :disabled="!draft.style.trim() || conflict || !valid" @click="save">保存</UiButton>
        </template>
    </UiDialog>
</template>
<style scoped>
.profile-editor { display:grid; gap:12px; font-size:13px; }
.line, label { display:flex; flex-wrap:wrap; align-items:center; gap:8px; }
.line label:first-child { flex:1; min-width:180px; }
.line label:first-child input { flex:1; }
.weights,.groups { display:grid; gap:8px 16px; grid-template-columns:repeat(auto-fit,minmax(172px,1fr)); }
.weights label { justify-content:space-between; }
.set { display:grid; grid-template-columns:96px minmax(0,1fr); align-items:center; }
strong { color:var(--cx-gold); margin-top:4px; }
[role=alert] { color:var(--cx-up); }
</style>
