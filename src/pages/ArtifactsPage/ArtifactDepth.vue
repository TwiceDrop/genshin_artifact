<script setup>
import {computed,inject,ref,watch} from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiMultiSelect from '@/components/ui/UiMultiSelect.vue'
import {usePresetStore} from '@/store/pinia/preset'
import {weaponData} from '@/assets/weapon'
import locale from '@/i18n/generated/zh-cn.json'
import {restorePresetConfiguration} from '@/utils/preset-view'
import {PANEL_STATS} from '../../../beta-data/panel-search.mjs'
import {DAMAGE_REACTION_LABELS} from '@/algorithms/reaction-labels.mjs'
import {setLabels,roster,useMatchWorker} from './artifact-matching'
import {options,positions,useCompetition} from './artifact-competition'
import {percent} from './score-percent'

const props=defineProps({item:Object,profile:Object,removal:Array,queue:Array})
const emit=defineEmits(['verify','plan'])
const open=ref(false),selected=ref([]),extra=ref([]),style=ref('')
const objective=ref('normal'),threshold=ref(0),recharge=ref(null),rebuild=ref(false)
const {input,account,people}=useCompetition()
const catalog=inject('artifactMatch')
const store=usePresetStore()
const job=useMatchWorker(0,()=>new Worker(new URL('../../workers/artifact_depth.worker.js',import.meta.url)))
const {result,progress,error}=job
const weaponTitle=id=>locale[weaponData[id]?.nameLocale] || id
const roles=computed(()=>store.allFlat.value.map(({name,item})=>({
    value:name,label:name,role:roster.find(r=>r.ids.includes(item.character.name))?.name,
})).filter(p=>p.role && (!people.value.length || people.value.includes(p.role)) && (!props.profile || props.profile.name===p.role)))
const targets=[...options(DAMAGE_REACTION_LABELS),{value:'dsl',label:'DSL 组合目标'},
    ...PANEL_STATS.map(({key,label})=>({value:key,label}))]
const actor=computed(()=>roles.value.find(r=>r.value===selected.value[0])?.role)
const flows=computed(()=>catalog.profiles.filter(p=>p.name===actor.value))
const inventory=computed(()=>new Map(input.value.items.map(a=>[a.id,a])))
const other=computed(()=>input.value.items.filter(a=>a.id!==props.item?.id).map(a=>({
    value:String(a.id),label:setLabels[a.setName]+' · '+positions[a.position]+' +'+a.level+' #'+a.id,
})))
function describe(ids) {
    return ids.map(id=>setLabels[inventory.value.get(id).setName]+' #'+id).join('、')
}
function start() {
    open.value=true
    if (props.profile?.preset) selected.value=[props.profile.preset]
    if (props.profile) style.value=props.profile.id
}
const partial=ref(null)
watch(roles,values=>{
    const kept=selected.value.filter(name=>values.some(v=>v.value===name))
    if(kept.length!==selected.value.length)selected.value=kept
})
function reset() {
    job.cancel()
    partial.value=result.value=null
    error.value=''
    if (props.removal) emit('verify',null)
    if (props.queue) emit('plan',null)
}
watch([input,()=>store.presets.value,selected,extra,style,objective,threshold,recharge,rebuild,()=>props.removal,()=>props.queue],reset,{deep:true})
watch(account,()=>{open.value=false;selected.value=[]})
watch(open,v=>{if(!v && progress.value) stop()})
function stop() {
    partial.value=progress.value
    job.cancel()
}
function run(onlySwap=false) {
    reset()
    const base=input.value
    const entries=selected.value.map(name=>{
        const preset=restorePresetConfiguration(store.presets.value[name].item)
        const role=roles.value.find(r=>r.value===name).role
        const wear=base.items.filter(a=>base.owners[a.id]===role).map(a=>a.id)
        const profile=selected.value.length===1 && style.value || catalog.profiles.find(p=>p.preset===name)?.id
        return {preset,role,name,wear,profile}
    })
    const profiles=Array.from(new Map([...base.profiles,...catalog.profiles.filter(p=>entries.some(e=>e.profile===p.id))].map(p=>[p.id,p])).values())
    const ids=props.removal || props.queue || [props.item.id,...extra.value.map(Number)]
    job.run({...base,profiles,entries,ids,presets:store.presets.value,removal:!!props.removal,objective:objective.value,
        threshold:threshold.value,tolerance:threshold.value,onlySwap,rebuild:!onlySwap && rebuild.value,recharge:recharge.value})
}
watch(result,value=>{
    if(!value)return
    if(props.removal) emit('verify',value)
    if(props.queue) emit('plan',{rows:value,objective:objective.value,threshold:threshold.value,recharge:recharge.value})
})
const running=computed(()=>progress.value || partial.value)
const rows=computed(()=>props.removal ? result.value?.initial.map((r,i)=>({name:r.name,swap:r,search:result.value.final[i]})) :
    result.value || (running.value?.partial?[running.value.partial]:[]))
const kind=key=>PANEL_STATS.find(s=>s.key===key)?.label || key
const fmt=n=>n==null?'—':Number(n.toFixed(3)).toLocaleString('zh-CN',{maximumFractionDigits:3})
const chance=n=>n==null?'—':percent(n)
</script>
<template>
    <UiButton size="small" @click="start">{{ removal?'验证配装影响':queue?'验证强化目标':'深度分析' }}</UiButton>
    <UiDialog v-model="open" width="850px" :title="removal?'验证配装影响':'深度分析'" content-class="art-filter-sheet">
        <div class="depth">
            <p v-if="!roles.length">角色预设 · 暂无数据</p>
            <template v-else>
                <div class="pair">
                    <UiMultiSelect v-if="!queue" v-model="selected" label="角色预设" :options="roles" @update:model-value="style=''" />
                    <UiSelect v-else :model-value="selected[0]" placeholder="角色预设" label="角色预设" :options="roles" @update:model-value="selected=[$event];style=''" />
                    <UiSelect v-model="objective" label="分析目标" :options="targets" />
                </div>
                <details>
                    <summary>流派、目标与面板限制</summary>
                    <div class="pair">
                        <UiSelect v-if="selected.length===1" v-model="style" label="培养流派"
                            :options="[{label:'预设',value:''},...flows.map(p=>({value:p.id,label:p.style}))]" />
                        <label>最低充能 %<UiNumberInput v-model="recharge" :min="0" allow-empty /></label>
                        <label>{{ removal?'允许损失':'目标提升' }} %<UiNumberInput v-model="threshold" :min="0" :precision="2" /></label>
                        <UiCheckbox v-if="!removal && !queue" v-model="rebuild">满级按重新配装验证</UiCheckbox>
                    </div>
                    <UiMultiSelect v-if="item" v-model="extra" label="批量验证" :options="other" />
                    <div v-for="name in selected" :key="name">
                        {{ name }} · {{ weaponTitle(store.presets.value[name]?.item.weapon.name) }} · {{ store.presets.value[name]?.item.character.constellation }} 命
                        · 队友 {{ store.presets.value[name]?.item.teamContext?.length || 0 }}
                    </div>
                </details>
                <div class="buttons">
                    <UiButton v-if="progress" @click="stop">停止搜索 · {{ progress.done }}/{{ progress.total }}</UiButton>
                    <template v-else>
                        <UiButton v-if="!removal" :disabled="!selected.length" variant="primary" @click="run(true)">单件替换</UiButton>
                        <UiButton v-if="!queue" :disabled="!selected.length" @click="run(false)">{{ removal?'验证配装影响':'重新配装' }}</UiButton>
                    </template>
                </div>
            </template>
            <p v-if="error" role="alert">待验证 · {{ error }}</p>
            <div v-if="running">当前找到的最佳方案 {{ fmt(running.best?.value) }}</div>
            <template v-if="result && removal">
                <strong>最终可标记 {{ result.ids.length }} 件</strong>
                <div v-for="r in result.restored" :key="r.id">人工复核 · 加回 #{{ r.id }} · {{ r.name }} · {{ r.reason }}</div>
            </template>
            <section v-for="(r,i) in rows" :key="i">
                <strong>{{ r.name }} {{ r.id!=null?'#'+r.id:'' }} {{ r.worn?'已穿戴':'' }}</strong>
                <div class="pair">
                    <template v-for="(key,j) in ['swap','search']" :key="key">
                        <div v-if="r[key]" class="comparison">
                            <b>{{ (removal?['整批移除','加回后']:['单件替换','重新配装'])[j] }} · {{ kind(r[key].after?.kind) }}</b>
                            <div>{{ r[key].status }}</div>
                            <template v-if="r[key].before || r[key].after">
                                {{ fmt(r[key].before?.value) }} → {{ fmt(r[key].after?.value) }}
                                <strong v-if="r[key].gain!=null">{{ r[key].gain>0?'+':'' }}{{ fmt(r[key].gain) }}
                                    {{ r[key].percent!=null?'（'+fmt(r[key].percent*100)+'%）':'' }}</strong>
                                <div v-for="side in ['before','after']" :key="side">
                                    <details v-if="r[key][side]">
                                        <summary>{{ side==='before'?'对照':'候选' }} · {{ r[key][side].gaps.join('、') || '可行' }}</summary>
                                        {{ describe(r[key][side].ids) }}
                                        <div v-if="r[key][side].borrowed.length">借用 · {{ r[key][side].borrowed.join('、') }}</div>
                                        <div v-for="s in PANEL_STATS" :key="s.key">{{ s.label }} {{ fmt(r[key][side].panel[s.key]*(s.percent?100:1)) }}{{ s.percent?'%':'' }}</div>
                                    </details>
                                </div>
                            </template>
                        </div>
                    </template>
                </div>
                <div v-if="!removal">仓库合格线 {{ fmt(r.line) }} · 满级评分达标 {{ chance(r.chance) }}</div>
                <template v-if="r.future">
                    <div>满级可行 {{ chance(r.future.feasible) }} · 正提升 {{ chance(r.future.positive) }} · 持平 {{ chance(r.future.equal) }} · 目标达标 {{ chance(r.future.target) }}</div>
                    <div>成功时平均提升 {{ fmt(r.future.mean) }} · 平均可获得收益 {{ fmt(r.future.expected) }}</div>
                </template>
            </section>
        </div>
    </UiDialog>
</template>
<style scoped>
.depth {display:grid;grid-template-columns:minmax(0,1fr);gap:14px;font-size:14px;line-height:1.9;overflow-wrap:anywhere}
.pair {display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px;margin-block:6px}
.depth :deep(.select-trigger) {width:100%;min-width:0}
.buttons {display:flex;gap:8px}
summary {color:var(--cx-gold);cursor:pointer}
.comparison {border-radius:10px;padding:12px;background:var(--cx-step)}
.comparison strong {display:block;color:var(--cx-gold);font-size:18px}
@media(max-width:600px){.pair{grid-template-columns:minmax(0,1fr)}}
</style>
