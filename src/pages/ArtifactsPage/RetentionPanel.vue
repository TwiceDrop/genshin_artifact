<script setup>
import ArtifactDepth from './ArtifactDepth.vue'
import {computed,ref,watch} from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiMultiSelect from '@/components/ui/UiMultiSelect.vue'
import {artifactTags, mainStatMap} from '@/constants/artifact'
import {strategies,marks} from '@/algorithms/artifact-retention.mjs'
import CompetitionSettings from './CompetitionSettings.vue'
import {options,positions,scopes} from './artifact-competition'
import {setLabels} from './artifact-matching'

const props=defineProps({review:Object})
const r=props.review
const choices = [...Object.entries(strategies).map(([value,v])=>({value,label:v.label+' · '+v.clean+'% / '+v.trial+'%'})),
    {value:'custom',label:'自定义'}]
const policy=computed(()=>r.draft.policy)
const changes=computed(()=>r.compare.result?.records.filter(row=>row.mark!==r.byId.get(row.id)?.mark))
const items=computed(()=>new Map(r.request.items.map(a=>[a.id,a])))
function display(id) {
    const a=items.value.get(id)
    return setLabels[a.setName]+' · '+positions[a.position]+' +'+a.level+' #'+id
}
function mains(slot) {
    const keys=slot ? mainStatMap[slot] : [...new Set(Object.values(mainStatMap).flat())]
    return [{value:'',label:'全部主词条'},...keys.map(value=>({value,label:artifactTags[value].chs}))]
}
const plan=computed(()=>r.simulation.result)
const verified=ref(undefined)
watch(plan,()=>{verified.value=undefined})
const allowed=computed(()=>verified.value===undefined?plan.value?.ids:verified.value?.ids)
</script>
<template>
    <UiDialog v-model="r.editing" title="留清策略" width="720px" content-class="art-filter-sheet">
        <div v-if="r.draft" class="review-form">
            <UiSelect v-model="policy.strategy" :options="choices" label="策略"
                @update:model-value="Object.assign(policy,strategies[$event])" />
            <div class="pair">
                <label>清理门槛 %
                    <UiNumberInput v-model="policy.clean" :min="0" :max="policy.trial" :disabled="policy.strategy!=='custom'" />
                </label>
                <label>试强化门槛 %
                    <UiNumberInput v-model="policy.trial" :min="policy.clean" :max="100" :disabled="policy.strategy!=='custom'" />
                </label>
            </div>
            <details>
                <summary>{{ scopes[r.draft.settings.scope] }} · 保留前 {{ r.draft.settings.keep }} 件 · 储备规则 {{ r.draft.settings.rules.length }}</summary>
                <CompetitionSettings :draft="r.draft.settings" :items="r.request.items" />
            </details>
            <details>
                <summary>重要配装 {{ policy.important.length }} · 保护例外 {{ policy.exceptions.length }}</summary>
                <UiMultiSelect v-model="policy.important" label="重要配装" :options="r.loadouts" />
                <div v-for="(rule,i) in policy.exceptions" :key="i" class="pair">
                    <UiSelect v-model="rule.set" label="保护套装" :options="options({'':'全部套装',...setLabels})" />
                    <UiSelect v-model="rule.slot" label="保护部位" :options="options({'':'全部部位',...positions})" @update:model-value="rule.main=''" />
                    <UiSelect v-model="rule.main" label="保护主词条" :options="mains(rule.slot)" />
                    <UiButton @click="policy.exceptions.splice(i,1)">移除例外</UiButton>
                </div>
                <UiButton @click="policy.exceptions.push({slot:'',set:'',main:'',tags:[]})">新增保护例外</UiButton>
            </details>
            <div v-if="changes">
                <strong>标记变化 {{ changes.length }} 件</strong>
                <p v-if="r.compare.result.missing.length">待完善 · {{ r.compare.result.missing.join('、') }}</p>
                <div v-for="row in changes" :key="row.id">{{ display(row.id) }} · {{ marks[r.byId.get(row.id)?.mark] }} → {{ marks[row.mark] }}</div>
            </div>
            <p v-if="r.compare.error" role="alert">{{ r.compare.error }}</p>
        </div>
        <template #footer>
            <UiButton v-if="r.compare.progress" @click="r.compare.cancel">取消 {{ r.compare.progress.done }}/{{ r.compare.progress.total }}</UiButton>
            <UiButton v-else-if="!changes" variant="primary" @click="r.check">预览变化</UiButton>
            <UiButton v-else variant="primary" @click="r.apply">应用策略</UiButton>
        </template>
    </UiDialog>
    <UiDialog v-model="r.preview" title="批量预览" width="700px" content-class="art-filter-sheet">
        <div v-if="plan" class="review-form">
            <strong>预计释放 {{ plan.ids.length }} 格 · 剩余空闲成品 {{ plan.idle }} 件</strong>
            <details><summary>受影响角色 {{ plan.actors.length }}</summary>{{ plan.actors.join('、') }}</details>
            <div v-for="(rule,i) in plan.remaining" :key="i">
                {{ setLabels[rule.set] }} {{ positions[rule.slot] }} {{ artifactTags[rule.main]?.chs }}
                储备 {{ rule.available }} / {{ rule.reserve }}
            </div>
            <div v-for="row in plan.withdrawn" :key="row.id">撤回 · {{ display(row.id) }} · {{ row.reason }}</div>
            <ArtifactDepth v-if="plan.ids.length" :removal="plan.ids" @verify="verified=$event" />
            <strong v-if="verified!==undefined">{{ verified ? '最终可标记 '+verified.ids.length+' 件 · 人工复核 '+verified.restored.length+' 件':'待验证' }}</strong>
            <details open><summary>待清理 {{ allowed?.length ?? 0 }} 件</summary>
                <div v-for="id in allowed" :key="id">{{ display(id) }}</div>
            </details>
        </div>
        <p v-if="r.simulation.error" role="alert">{{ r.simulation.error }}</p>
        <template #footer>
            <UiButton @click="r.preview=false">取消 {{ r.simulation.progress?.done }}</UiButton>
            <UiButton variant="primary" :disabled="!allowed?.length" @click="r.confirm(allowed)">标记待清理</UiButton>
        </template>
    </UiDialog>
</template>
<style scoped>
.review-form {display:grid;grid-template-columns:minmax(0,1fr);gap:14px;line-height:1.9;font-size:14px;overflow-wrap:anywhere}
summary {cursor:pointer;color:var(--cx-gold);padding:6px 0}
.pair {display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px;margin-bottom:8px}
.review-form :deep(.select-trigger) {width:100%;min-width:0}
</style>
