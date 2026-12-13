<script setup>
import { computed, inject } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiMultiSelect from '@/components/ui/UiMultiSelect.vue'
import { artifactTags, mainStatMap, subStats } from '@/constants/artifact'
import { names, setLabels } from './artifact-matching'
import { options, modes, scopes, pools, positions } from './artifact-competition'

const props = defineProps({ draft:Object, items:Array })
const catalog = inject('artifactMatch')
const desk = inject('appraisalCompetition',null)
const stats = keys => keys.map(value => ({ value, label:artifactTags[value].chs }))
const sets = options({ '':'全部套装', ...setLabels })
const allowed = computed(() => catalog.profiles.filter(p => props.draft.people.includes(p.name))
    .map(p => ({ value:p.id,label:p.name + ' · ' + p.style })))
const candidates = computed(() => props.items.filter(a => a.level === 20).map(a => ({
    value:String(a.id),label:setLabels[a.setName] + ' · ' + positions[a.position] + ' · ' + artifactTags[a.mainTag.name].chs + ' #' + a.id,
})))
function move(index) {
    const list = props.draft.priority
    list.splice(index-1,0,list.splice(index,1)[0])
}
</script>
<template>
    <div class="competition-settings">
        <div class="fields">
            <label class="keep-count">保留前 N 件<UiNumberInput v-model="draft.keep" :min="1" :step="1" /></label>
            <label>最低评分<UiNumberInput v-model="draft.minimum" allow-empty :min="0" :precision="1" :step=".1" /></label>
            <label>竞争池<UiSelect v-model="draft.pool" label="竞争池" :options="options(pools)" /></label>
            <label>占用模式<UiSelect v-model="draft.mode" label="占用模式" :options="options(modes)" /></label>
            <label v-if="!desk?.people.value.length">需求范围<UiSelect v-model="draft.scope" label="需求范围" :options="options(scopes)"
                @update:model-value="draft.style = ''" /></label>
            <UiCheckbox v-model="draft.mixed">跨主词条综合比较</UiCheckbox>
        </div>
        <template v-if="draft.scope === 'manual'">
            <UiMultiSelect v-if="!desk?.people.value.length" v-model="draft.people" label="指定角色" :options="names" @update:model-value="draft.style = ''" />
            <UiSelect v-model="draft.style" label="培养流派" :options="[{value:'',label:'全部流派'},...allowed]" />
        </template>
        <UiMultiSelect v-if="draft.mode === 'protect'" v-model="draft.protected" label="保护角色" :options="names" />
        <UiMultiSelect v-if="draft.mode === 'team'" v-model="draft.team" label="队伍成员" :options="names" />
        <template v-if="['team','independent'].includes(draft.mode)">
            <b>培养优先级</b>
            <UiMultiSelect v-model="draft.priority" label="选择优先角色" :options="names" />
            <div class="priorities">
                <UiButton v-for="(name,i) in draft.priority" :key="name" size="small" :disabled="!i" @click="move(i)">
                    {{ i+1 }} · {{ name }} ↑
                </UiButton>
            </div>
        </template>
        <details>
            <summary>共同排除的候选成品 · {{ draft.joint.length }}</summary>
            <UiMultiSelect :model-value="draft.joint.map(String)" :options="candidates" label="选择不参与替代的成品"
                @update:model-value="draft.joint = $event.map(Number)" />
        </details>
        <div class="row">
            <b>最低空闲成品储备</b>
            <UiButton size="small" @click="draft.rules.push({slot:'',set:'',main:'',tags:[],reserve:null})">新增储备规则</UiButton>
        </div>
        <div v-for="(rule,index) in draft.rules" :key="index" class="rule">
            <UiSelect v-model="rule.set" :options="sets" label="储备套装" />
            <UiSelect v-model="rule.slot" :options="options({'':'全部部位', ...positions})" label="储备部位"
                @update:model-value="rule.main = ''" />
            <UiSelect v-model="rule.main" label="储备主词条"
                :options="[{value:'',label:'全部主词条'},...stats(rule.slot ? mainStatMap[rule.slot] : [...new Set(Object.values(mainStatMap).flat())])]" />
            <UiMultiSelect v-model="rule.tags" label="同时具备的副词条" :options="stats(subStats)" />
            <label>目标件数<UiNumberInput v-model="rule.reserve" :min="0" :step="1" /></label>
            <UiButton size="small" @click="draft.rules.splice(index,1)">移除规则</UiButton>
        </div>
    </div>
</template>
<style scoped>
.competition-settings { display:grid; grid-template-columns:minmax(0,1fr); gap:12px; font-size:13px; }
.fields,.rule { display:grid; gap:12px 18px; grid-template-columns:repeat(auto-fit,minmax(218px,1fr)); }
.rule { padding:12px; border-radius:10px; background:var(--cx-step); }
label,.row,.priorities { display:flex; align-items:center; justify-content:space-between; gap:8px; }
.priorities { justify-content:start; flex-wrap:wrap; }
label :deep([role=combobox]) { flex:1; min-width:0; max-width:155px; }
summary { cursor:pointer; color:var(--cx-gold); padding-block:6px; }
</style>
