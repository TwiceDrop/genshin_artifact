<script setup>
import {computed,ref,reactive,watch} from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiMultiSelect from '@/components/ui/UiMultiSelect.vue'
import {artifactTags} from '@/constants/artifact'
import {useArtifactStore} from '@/store/pinia/artifact'
import {PANEL_STATS} from '../../../beta-data/panel-search.mjs'
import {marks} from '@/algorithms/artifact-retention.mjs'
import {action,allocate,cost,progressMax} from '@/algorithms/artifact-planning.mjs'
import {positions,options,num} from './artifact-competition'
import {names,setLabels,useMatchWorker} from './artifact-matching'
import {percent} from './score-percent'
import AddArtifactDialog from './AddArtifactDialog'
import ArtifactDepth from './ArtifactDepth.vue'

const props=defineProps({review:Object,item:Object,sets:Array})
const emit=defineEmits(['choose'])
const r=props.review, inventory=useArtifactStore()
const editing=ref(null)
const config=reactive({xp:0,mora:0,saveXp:0,saveMora:0,mode:'gap',priority:[...r.request.settings.priority]})
const stage=ref(''),slot=ref(''),set=ref(''),people=ref([]),manual=ref({}),xpById=ref({}),actual=ref(null)
const flow=ref(''),limit=ref(20)
const forecast=useMatchWorker(0)
const {result,error,progress}=forecast
const record=computed(()=>r.byId.get(props.item?.id))
const logged=ref(null)
const completed=ref(new Map())
const flows=computed(()=>record.value?.targets||[])
const target=computed(()=>actual.value ? actual.value.objective==='recharge' && actual.value.recharge!=null ?
    '充能 ≥ '+actual.value.recharge+'%' : '实际提升 '+actual.value.threshold+'%' : '进入仓库前三')
const budget=options({xp:'可用经验',mora:'可用摩拉',saveXp:'保留经验',saveMora:'保留摩拉'})
const priorityModes=options({gap:'优先补缺',gain:'最大收益',save:'节省资源'})
const levels=[{label:'全部等级',value:''},...Array.from({length:20},(_,i)=>({label:'+'+i,value:String(i)}))]
const availableNames=computed(()=>names.filter(n=>r.request.settings.people.includes(n.value)))
watch(()=>r.request.settings.people,next=>{
    people.value=people.value.filter(n=>next.includes(n))
    config.priority=config.priority.filter(n=>next.includes(n))
},{immediate:true})
const choices=options({'':'自动',must:'必选',skip:'暂不投入'})
const pieces=computed(()=>r.request.items.filter(a=>a.level<20 && r.byId.get(a.id)?.valid &&
    (!slot.value || slot.value===a.position) && (!set.value || set.value===a.setName) &&
    (!stage.value || Number(stage.value)===a.level)))
const ids=computed(()=>pieces.value.map(a=>a.id))
const actualById=computed(()=>new Map(actual.value?.rows.map(row=>[row.id,row])))
const priority=name=>config.priority.includes(name)?config.priority.indexOf(name):config.priority.length
function best(record) {
    const all=record.targets.filter(t=>!people.value.length || people.value.includes(t.name))
    const invest=t=>t.rank>3 && t.top3>0 && t.top3*100+1e-9>=r.request.policy.trial
    return all.sort((a,b)=>priority(a.name)-priority(b.name) || Number(invest(b))-Number(invest(a)) ||
        b.gainThird-a.gainThird || b.top3-a.top3)[0]
}
function entry(a,chosen) {
    const row=r.byId.get(a.id)
    const within=xpById.value[a.id+'@'+a.level]
    const expense=cost(a.level,within)
    const deep=actualById.value.get(a.id)
    const charge=actual.value?.objective==='recharge' && actual.value.recharge!=null
    const real=deep?.future
    if (actual.value ? !real || (!charge && (!deep.swap.before?.valid || !deep.swap.before.value)) : !chosen) return null
    const probability=real?real.target:chosen.top3
    const expected=real?real.targetGain:chosen.gainThird
    const reached=real?deep.swap.after?.valid && (charge || deep.swap.gain>0 && deep.swap.percent>=actual.value.threshold/100):chosen.rank<=3
    const advice=action(probability,r.request.policy.trial,reached,expense.level)
    return {id:a.id,piece:a,level:a.level,position:a.position,within,expense,probability,reached,
        expected,mean:probability?expected/probability:null,advice,pause:advice==='暂停投入',
        role:real?deep.role:chosen.name,style:real?deep.name:chosen.style,shortage:chosen?.shortage,
        must:manual.value[a.id]==='must',skip:manual.value[a.id]==='skip' || row.manualMark==='pending',
        unit:real?(PANEL_STATS.find(s=>s.key===deep.swap.after.kind)?.label || deep.swap.after.kind):'评分'}
}
const chosen=computed(()=>flows.value.find(t=>t.id===flow.value) || (record.value && best(record.value)))
const single=computed(()=>record.value?.valid && props.item?.level<20 ? entry(props.item,chosen.value):null)
const branches=computed(()=>actual.value?actualById.value.get(props.item.id)?.future?.next:result.value?.next)
function currentChoice(a) {
    return a.id===props.item?.id && flow.value ? chosen.value : best(r.byId.get(a.id))
}
const plans=computed(()=>{
    const all=pieces.value.map(a=>entry(a,currentChoice(a))).filter(Boolean)
    return allocate([...all,...completed.value.values()],config)
})
const total=computed(()=>plans.value.at(-1)?.used || 0)
watch(()=>props.item?.id,()=>{flow.value=''})
watch([chosen,()=>props.item,actual],()=>{
    forecast.cancel()
    result.value=null
    if (actual.value || !chosen.value || !props.item || props.item.level===20)return
    const profile=r.request.profiles.find(p=>p.id===chosen.value.id)
    forecast.run({forecast:true,item:props.item,profile,third:chosen.value.third,profiles:[profile]})
},{immediate:true})
// Only a confirmed entry updates the local plan. The game is never charged.
watch(()=>r.request.items.map(a=>[a.id,a.level]),(next,previous)=>{
    const old=new Map(previous)
    for (const [id,level] of next) {
        const before=old.get(id)
        if (!(level>before)) continue
        const spent=cost(level).spent-cost(before,xpById.value[id+'@'+before]).spent
        if (!logged.value) logged.value={xp:0,mora:0}
        logged.value.xp+=spent
        logged.value.mora+=spent
        manual.value[id]=''
    }
})
function book() {
    config.xp-=logged.value.xp
    config.mora-=logged.value.mora
    logged.value=null
}
function recordUpgrade(draft) {
    const a=props.item
    const pending=a.unactivatedTags?.[0]
    if (pending && (draft.normalTags.length===4 || draft.mainTag.name===pending.name ||
        draft.normalTags.some(t=>t.name===pending.name)))draft.unactivatedTags=[]
    if (single.value && draft.level===20) completed.value.set(a.id,{role:single.value.role,position:a.position,level:20,reached:false})
    inventory.updateArtifact(a.id,draft)
    editing.value=null
}
watch(()=>r.report,value=>{
    if (!value) return
    for (const [id,prior] of completed.value) {
        const row=r.byId.get(id)
        prior.reached=!!row?.fulfilled.includes(prior.role)
    }
})
const fmt=n=>n==null?'—':n.toFixed(2)
function nextAction(branch) {
    if(single.value.expense.level===20)return '已满级'
    if(single.value.reached)return '已达标'
    return branch.target>0 && branch.target*100+1e-9>=r.request.policy.trial?'继续':'暂停'
}
const groups=computed(()=>{
    const sorted=new Map()
    for (const b of branches.value || []) {
        if(!sorted.has(b.name))sorted.set(b.name,[])
        sorted.get(b.name).push(b)
    }
    return Array.from(sorted,([name,tiers])=>{
        const probability=tiers.reduce((sum,b)=>sum+b.probability,0)
        const weighted=key=>tiers.reduce((sum,b)=>sum+b.probability*b[key],0)/probability
        const statuses=[...new Set(tiers.map(nextAction))]
        return {name,tiers,probability,status:statuses.length===1?statuses[0]:'分档',
            target:weighted('target'),gain:weighted(actual.value?'targetGain':'expected')}
    })
})
</script>
<template>
    <div class="plan" v-if="item && record">
        <AddArtifactDialog v-if="editing" :model-value="true" :initial="editing"
            @update:model-value="editing=null" @confirm="recordUpgrade" />
        <div class="line">
            <strong>{{ target }}</strong>
            <UiButton v-if="actual" size="small" @click="actual=null">仓库前三</UiButton>
            <ArtifactDepth v-if="ids.length" :queue="ids" @plan="actual=$event" />
        </div>
        <div class="advice">
            <div class="line">
                <b>{{ item.level===20?'已满级':single?.advice || '待验证' }}</b>
                <span>{{ marks[record.mark] }}</span>
                <UiSelect v-if="item.level<20" :model-value="manual[item.id] || ''" label="投入选择" :options="choices"
                    @update:model-value="manual[item.id]=$event" />
            </div>
            <template v-if="single">
                <div>{{ single.role }} · {{ single.style }} · 达标 {{ percent(single.probability) }} · 成功时平均提升 {{ fmt(single.mean) }} {{ single.unit }}</div>
                <div v-if="!actual">{{ chosen.third==null?'储备不足':'第三名 '+num(chosen.third) }} · 试强化门槛 {{ r.request.policy.trial }}%</div>
                <div class="pair costs">
                    <div>下次判断 +{{ single.expense.level }}<strong>{{ single.expense.next.toLocaleString() }}</strong>经验 / 摩拉</div>
                    <div>强化至 +20<strong>{{ single.expense.full.toLocaleString() }}</strong>经验 / 摩拉</div>
                </div>
                <details>
                    <summary>强化进度 · {{ single.expense.estimated?'按本级 0 经验估算':'已投入 '+single.expense.spent+' 经验' }}</summary>
                    <div class="line">
                        <label>本级已有经验<UiNumberInput v-model="xpById[item.id+'@'+item.level]" allow-empty :min="0" :max="progressMax(item.level)" /></label>
                        <span>已投入 {{ (single.expense.spent).toLocaleString() }} 经验</span>
                        <UiButton size="small" @click="editing=item">录入强化结果</UiButton>
                    </div>
                </details>
                <details>
                    <summary>下一次强化 · 何时停手</summary>
                    <UiSelect v-if="!actual" v-model="flow" label="目标角色与流派"
                        :options="[{label:'按优先级',value:''},...flows.map(t=>({value:t.id,label:t.name+' · '+t.style}))]" />
                    <UiButton v-if="progress" @click="forecast.cancel">取消</UiButton>
                    <p v-if="error">{{ error }}</p>
                    <div class="rolls" v-if="branches">
                        <details v-for="group in groups" :key="group.name">
                            <summary>
                                <span>{{ artifactTags[group.name].chs }} · {{ percent(group.probability) }}</span>
                                <b :class="{positive:group.status==='继续'}">{{ group.status }}</b>
                                <small>满级达标 {{ percent(group.target) }} · 预期收益 {{ fmt(group.gain) }}</small>
                            </summary>
                            <div v-for="(b,i) in group.tiers" :key="i" class="tier">
                                <span>+{{ artifactTags[b.name].percentage ? fmt(b.increment*100)+'%' : fmt(b.increment) }} · {{ percent(b.probability) }}</span>
                                <b :class="{positive:nextAction(b)==='继续'}">{{ nextAction(b) }}</b>
                                <small>满级达标 {{ percent(b.target) }} · 预期收益 {{ fmt(actual?b.targetGain:b.expected) }}</small>
                            </div>
                        </details>
                    </div>
                </details>
            </template>
            <div v-else-if="item.level<20">{{ record.reason }}</div>
        </div>
        <div class="line">
            <strong>强化队列 · {{ plans.length }} 件</strong>
            <UiSelect v-model="config.mode" label="排序依据" :options="priorityModes" />
        </div>
        <details>
            <summary>培养角色与筛选</summary>
            <div class="pair">
                <UiMultiSelect v-model="people" label="培养角色" :options="availableNames" />
                <UiMultiSelect v-model="config.priority" label="角色优先级" :options="availableNames" />
                <UiSelect v-model="slot" label="队列部位" :options="options({'':'全部部位',...positions})" />
                <UiSelect v-model="set" label="队列套装" :options="sets" />
                <UiSelect v-model="stage" label="当前等级" :options="levels" />
            </div>
            <div>{{ config.priority.join(' → ') }}</div>
        </details>
        <details>
            <summary>资源预算 · 经验 {{ (config.xp).toLocaleString() }} · 摩拉 {{ (config.mora).toLocaleString() }}</summary>
            <div class="pair funds">
                <label v-for="field in budget" :key="field.value">{{ field.label }}<UiNumberInput v-model="config[field.value]" :min="0" /></label>
            </div>
        </details>
        <div v-if="logged" class="step">
            <strong>本次实际消耗</strong>
            <div class="pair">
                <label>经验<UiNumberInput v-model="logged.xp" :min="0" /></label>
                <label>摩拉<UiNumberInput v-model="logged.mora" :min="0" /></label>
            </div>
            <div class="line">
                <UiButton :disabled="logged.xp>config.xp || logged.mora>config.mora" @click="book">更新预算余额</UiButton>
                <UiButton @click="logged=null">取消</UiButton>
            </div>
        </div>
        <div class="ledger">预算内 {{ plans.filter(p=>p.fits).length }} 步 · 剩余经验 {{ (config.xp-total).toLocaleString() }} · 摩拉 {{ (config.mora-total).toLocaleString() }}</div>
        <div v-for="(p,i) in plans.slice(0,limit)" :key="p.id" class="step">
            <div class="line">
                <strong>{{ i+1 }} · {{ setLabels[p.piece.setName] }} · {{ positions[p.position] }} +{{ p.level }}</strong>
                <UiButton size="small" @click="emit('choose',p.piece)">查看</UiButton>
            </div>
            <div>{{ p.role }} · {{ p.style }} · {{ p.must?'必选':p.deferred?'同部位已达标':p.shortage?'储备不足':p.advice }}</div>
            <div>+{{ p.expense.level }} 复核 · 经验 / 摩拉各 {{ (p.expense.next).toLocaleString() }} · 达标 {{ percent(p.probability) }}</div>
            <div>成功时平均提升 {{ fmt(p.mean) }} {{ p.unit }} · 预期 {{ fmt(p.expected) }}</div>
            <b v-if="p.fits">预算内 · 累计各 {{ (p.used).toLocaleString() }} · 剩余经验 {{ (p.leftXp).toLocaleString() }} · 摩拉 {{ (p.leftMora).toLocaleString() }}</b>
            <b v-else>备选 · 缺经验 {{ p.needsXp.toLocaleString() }} · 缺摩拉 {{ p.needsMora.toLocaleString() }}</b>
            <div v-if="p.expense.level<20">继续至 +20 另需各 {{ (p.expense.full-p.expense.next).toLocaleString() }} · 达标概率 ≥ {{ r.request.policy.trial }}%</div>
        </div>
        <UiButton v-if="plans.length>limit" @click="limit+=20">显示更多</UiButton>
    </div>
</template>
<style scoped>
.plan {display:grid;grid-template-columns:minmax(0,1fr);gap:12px;font-size:13px;line-height:1.85;color:var(--cx-dim)}
.line {display:flex;flex-wrap:wrap;align-items:center;gap:8px}
.line>:first-child {margin-right:auto}
.line strong {font-size:16px;color:var(--cx-letter)}
.advice,.step {border-radius:12px;padding:12px 14px;background:var(--cx-step)}
.advice b,.step b,.ledger,summary {color:var(--cx-gold)}
.advice b {font-size:18px}
summary {cursor:pointer;min-height:32px;line-height:32px}
.pair {display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px;margin-block:8px}
.pair :deep(.select-trigger),details>:deep(.select-trigger) {width:100%;min-width:0}
.plan label {display:grid;gap:6px;min-width:0}
.plan label :deep(.ui-number-input) {width:100%;min-width:0}
@media(min-width:1120px) {.funds {grid-template-columns:repeat(4,minmax(0,1fr));gap:16px}}
.costs>div {padding:8px 12px;background:var(--cx-card);border-radius:10px}
.costs strong {display:block;color:var(--cx-letter);font-size:19px}
.rolls {display:grid;gap:6px;margin-top:8px;font-variant-numeric:tabular-nums}
.rolls details {padding:7px 12px;border-radius:8px;background:var(--cx-card)}
.rolls summary,.tier {display:grid;grid-template-columns:1fr auto;align-items:center;line-height:1.7;color:var(--cx-letter)}
.rolls summary:before {content:'▸';grid-row:1;grid-column:1;color:var(--cx-gold)}
.rolls details[open] summary:before {content:'▾'}
.rolls summary span {grid-row:1;grid-column:1;padding-left:16px}
.tier {padding:6px 0 6px 16px;border-top:1px solid var(--cx-border)}
.rolls small {grid-column:1/-1;color:var(--cx-dim);font-size:12px}
.rolls b {font-size:13px;color:var(--cx-dim)}
.rolls b.positive {color:var(--cx-teal)}
</style>
