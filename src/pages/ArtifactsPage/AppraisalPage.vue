<script setup>
import { computed, provide, toRefs, nextTick, onActivated, onDeactivated, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useScreen } from '@/composables/screen'
import ArtifactCard from '@/components/display/ArtifactCard.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import EnhancementPlan from './EnhancementPlan.vue'
import ArtifactPotential from './ArtifactPotential.vue'
import { options, positions, useCompetition } from './artifact-competition'
import {marks,strategies} from '@/algorithms/artifact-retention.mjs'
import {useRetention,manualLabels} from './use-retention'
import AppraisalCharacters from './AppraisalCharacters.vue'
import RetentionPanel from './RetentionPanel.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import { setLabels, names } from './artifact-matching'
import { percent } from './score-percent'
import { scoreCharacterOptions } from './score-character-options'

const router = useRouter()
const { width, geSmall } = useScreen()
const compact = computed(() => width.value < 1120)
const competition = useCompetition(true)
provide('appraisalCompetition',competition)
const {account,inventoryItems,people} = competition
const choosing=ref(false)
const trainingNames=computed(()=>names.filter(n=>!people.value.length || people.value.includes(n.value)))
const review = useRetention(competition)
const {progress,report,error,byId} = toRefs(review)
const category=ref(''), actor=ref(''), reason=ref(''), maximum=ref(null), minimum=ref(null)
const categories=computed(()=>Object.entries({...marks,pending:'待清理'}).map(([key,label])=>({
    key,label,count:report.value?.records.filter(r=>key==='pending'?r.manualMark===key:r.mark===key).length,
})))
const reasons=computed(()=>[{value:'',label:'全部原因'},...Array.from(new Set(report.value?.records.map(r=>r.reason)),value=>({value,label:value}))])
function included(id) {
    const r=byId.value.get(id)
    return !r || ((!category.value || category.value===r.mark || category.value===r.manualMark) &&
        (!actor.value || r.actors.includes(actor.value)) && (!reason.value || reason.value===r.reason) &&
        (maximum.value==null || r.probability!=null && r.probability*100<=maximum.value) && r.replacements>=minimum.value)
}
const decision=computed(()=>byId.value.get(current.value?.id))
const modes = options({ inventory:'仓库鉴定', potential:'胚子潜力', planning:'强化规划' })
const views = options({ match:'适配角色', competition:'仓库竞争力' })
const mode = ref('inventory'), view = ref('match')
const planned=ref(false)
function startAnalysis() {
    if (people.value.length) review.analyze()
    else choosing.value=true
}
function cancelSelection() {
    choosing.value=false
    if(mode.value==='planning' && !report.value)mode.value='inventory'
}
async function confirmSelection(next) {
    choosing.value=false
    const refreshing=!!report.value
    actor.value=reason.value=category.value=''
    competition.selectPeople(next)
    // Changing the range refreshes an existing report via useRetention.
    await nextTick()
    if (!refreshing) review.analyze()
}
watch(mode,v=>{
    if (v!=='planning')return
    planned.value=true
    if(!progress.value && !report.value)startAnalysis()
})
function viewStep(item) {
    reset()
    nextTick(()=>{
        page.value=Math.floor(filtered.value.findIndex(a=>a.id===item.id)/pageSize)+1
        choose(item)
        resultPanel.value?.scrollIntoView({block:'start'})
    })
}
const analysis = computed(() => mode.value === 'potential' ? 'potential' : view.value)
const active = ref(true), picking = ref(false)
const slot = ref(''), set = ref(''), unfinished = ref(false)
const slotOptions = options({ '':'全部部位', ...positions })
const setOptions = computed(() => [
    { value:'', label:'全部套装' },
    ...Array.from(new Set(inventoryItems.value.map(item => item.setName)), value => ({ value, label:setLabels[value] }))
        .sort((a,b) => a.label.localeCompare(b.label,'zh-CN')),
])
const filtered = computed(() => inventoryItems.value.filter(item =>
    included(item.id) && (!slot.value || item.position === slot.value) && (!set.value || item.setName === set.value) &&
    (!unfinished.value || item.level < 20)))
const selectedId = ref(null)
const pageSize = 20
const page = ref(1), list = ref(null)
const pageCount = computed(() => Math.ceil(filtered.value.length / pageSize))
const rows = computed(() => filtered.value.slice((page.value - 1) * pageSize, page.value * pageSize))
const current = computed(() => {
    const pool = compact.value ? inventoryItems.value : rows.value
    return pool.find(item => item.id === selectedId.value) ?? pool[0]
})
const resultPanel = ref(null)
watch(() => current.value?.id, () => {
    const panel = resultPanel.value
    if (active.value && !compact.value && panel && panel.getBoundingClientRect().top < 0) {
        panel.scrollIntoView({ block:'start' })
    }
}, { flush:'post' })
function reset() {
    category.value=actor.value=reason.value=''
    minimum.value=maximum.value=null
    slot.value = ''
    set.value = ''
    unfinished.value = false
}
function choose(item) {
    selectedId.value = item.id
    picking.value = false
}
function changePage(value) {
    page.value = value
    if (!compact.value) selectedId.value = rows.value[0].id
}
watch([slot, set, unfinished,category,actor,reason,minimum,maximum], () => {
    page.value = 1
    if (!compact.value) selectedId.value = filtered.value[0]?.id
})
watch(pageCount, count => { page.value = Math.min(page.value, Math.max(count, 1)) })
watch([page, slot, set, unfinished], () => { if (list.value) list.value.scrollTop = 0 })
watch(account, () => {
    choosing.value=false
    picking.value = false
    mode.value='inventory'
    planned.value=false
    selectedId.value = null
    page.value = 1
    reset()
})
watch(compact, async () => {
    picking.value=false
    await nextTick()
    if(active.value) document.querySelector('.appraisal .desk-title')?.scrollIntoView({block:'start'})
})
watch(picking, async open => {
    if (!open) return
    await nextTick()
    list.value?.querySelector('.selected')?.scrollIntoView({ block:'nearest' })
})
onActivated(() => { active.value = true })
onDeactivated(() => { active.value = false; picking.value = false; cancelSelection() })
</script>

<template>
    <div class="appraisal cx-scope cx-page-frame" :class="{ compact }">
        <header class="desk-title">
            <h1 v-if="geSmall" class="cx-panel-title"><i-ep-magic-stick aria-hidden="true" />鉴宝台</h1>
            <span>五星 · {{ inventoryItems.length }} 件</span>
            <UiButton v-if="inventoryItems.length && !progress && people.length" class="adjust" @click="choosing=true">
                已选 {{ people.length }} 人 · 调整
            </UiButton>
            <UiButton v-if="inventoryItems.length && !progress" class="analyze" variant="primary" @click="startAnalysis">
                <i-ep-magic-stick aria-hidden="true" />{{ report ? '重新分析' : '一键分析' }}
            </UiButton>
            <template v-if="progress">
                <progress aria-label="仓库分析" :max="progress.total || 1" :value="progress.done" />
                <span>{{ progress.done }}/{{ progress.total }}</span>
                <UiButton @click="review.cancel">取消</UiButton>
            </template>
            <UiButton v-if="compact && current" @click="picking = true"><i-ep-switch aria-hidden="true" />换件</UiButton>
        </header>

        <AppraisalCharacters v-if="choosing" @close="cancelSelection" @confirm="confirmSelection" />
        <RetentionPanel :review="review" />
        <div v-if="report" class="summary">
            <div class="pills"><UiButton v-for="c in categories" :key="c.key" :variant="category===c.key?'primary':'default'"
                @click="category=category===c.key?'':c.key; picking=compact">
                {{ c.label }} {{ c.count }}
            </UiButton>
            </div><UiButton class="strategy" size="small" variant="ghost" @click="review.edit">{{ strategies[review.state.policy.strategy]?.label || '自定义' }} · 留清策略</UiButton>
            <UiButton v-if="review.state.undo" @click="review.undo">撤销标记</UiButton>
        </div>
        <p v-if="error" role="alert">{{ error }}</p>
        <div v-if="!inventoryItems.length" class="cx-panel empty">
            <i-ep-box aria-hidden="true" />
            <strong>暂无数据</strong>
            <UiButton variant="primary" @click="router.push('/artifacts?import=1')">导入圣遗物文件</UiButton>
        </div>
        <div v-else class="desk">
            <component :is="compact ? UiDialog : 'aside'"
                v-bind="compact ? { modelValue:picking, title:'换件', contentClass:'art-filter-sheet', width:'520px' }
                    : { class:'cx-panel shelf', 'aria-label':'圣遗物' }"
                @update:model-value="picking = $event">
                <div class="picker">
                    <div class="filters">
                        <UiSelect v-model="slot" label="圣遗物位置" :options="slotOptions" />
                        <UiSelect v-model="set" label="圣遗物套装" :options="setOptions" />
                    </div>
                    <details v-if="report" class="extra">
                        <summary>更多筛选 · {{ marks[category] || manualLabels[category] || '全部' }}</summary>
                        <div class="filters">
                            <UiSelect v-model="actor" label="角色" :options="[{value:'',label:'全部角色'},...trainingNames]" />
                            <UiSelect v-model="reason" label="原因" :options="reasons" />
                            <label>达标概率 ≤ %<UiNumberInput v-model="maximum" allow-empty :min="0" :max="100" /></label>
                            <label>空闲替代 ≥<UiNumberInput v-model="minimum" allow-empty :min="0" /></label>
                            <UiButton @click="reset">重置筛选</UiButton>
                        </div>
                    </details>
                    <div class="counts">
                        <UiCheckbox v-model="unfinished">仅未满级</UiCheckbox>
                        <span>共 {{ filtered.length }} 件</span>
                    </div>
                    <div v-if="filtered.length" ref="list" class="pieces mona-scroll">
                        <div v-for="item in rows" :key="item.id" class="report-item">
                            <ArtifactCard :item="item" short-recharge
                                :selected="item.id === current?.id" :aria-pressed="item.id === current?.id" @open="choose(item)" />
                            <div v-if="report" class="batch-result">
                                <UiCheckbox v-if="byId.get(item.id).mark==='clean' && !byId.get(item.id).manualMark" :model-value="review.picked.includes(item.id)"
                                    @update:model-value="$event ? review.picked.push(item.id) : review.picked.splice(review.picked.indexOf(item.id),1)">
                                    建议清理
                                </UiCheckbox>
                                <b v-else>{{ marks[byId.get(item.id).mark] }}</b>
                                <span v-if="byId.get(item.id).manualMark">{{ manualLabels[byId.get(item.id).manualMark] }}</span>
                                <span>{{ byId.get(item.id).conflict ? '标记冲突' : byId.get(item.id).probability == null ? '—' : '达标 '+percent(byId.get(item.id).probability) }}</span>
                            </div>
                        </div>
                    </div>
                    <div v-else class="empty">
                        <span>暂无数据</span>
                        <UiButton @click="reset">重置筛选</UiButton>
                    </div>
                    <UiButton v-if="review.picked.length" variant="primary" @click="picking=false;review.simulate(review.picked)">批量预览 · {{ review.picked.length }}</UiButton>
                    <div v-if="pageCount > 1" class="pager">
                        <UiButton :disabled="page === 1" @click="changePage(page - 1)">上一页</UiButton>
                        <span>{{ page }} / {{ pageCount }}</span>
                        <UiButton :disabled="page === pageCount" @click="changePage(page + 1)">下一页</UiButton>
                    </div>
                </div>
            </component>

            <ArtifactCard v-if="compact && current" :item="current" short-recharge @open="picking = true" />
            <section v-if="current" ref="resultPanel" class="cx-panel appraisal-result">
                <header class="cx-panel-heading">
                    <div v-if="!compact" class="piece-name">
                        <strong>{{ setLabels[current.setName] }}</strong>
                        <span>{{ positions[current.position] }} +{{ current.level }}</span>
                        <i-ep-lock v-if="current.omit" aria-label="已锁定" />
                    </div>
                    <UiSegmentedControl v-model="mode" label="鉴宝台" :options="modes" class="modes" />
                </header>
                <div class="cx-panel-body">
                    <div v-if="decision && mode!=='planning'" class="decision">
                        <div class="line">
                            <strong>{{ marks[decision.mark] }}</strong>
                            <span>{{ decision.reason }}</span>
                            <span v-if="decision.probability!=null">联合达标 {{ percent(decision.probability) }}</span>
                            <span v-if="decision.conflict" role="alert">标记冲突</span>
                            <div class="actions"><UiButton v-if="decision.manualMark" size="small" @click="review.mark([current.id],null)">{{ manualLabels[decision.manualMark] }} · 取消</UiButton>
                            <template v-else>
                                <UiButton size="small" @click="review.mark([current.id],'protect')">手动保护</UiButton>
                                <UiButton size="small" @click="review.mark([current.id],'watch')">手动观望</UiButton>
                            </template>
                            </div>
                        </div>
                        <details>
                            <summary>判断依据 · 空闲替代 {{ decision.replacements }} 件</summary>
                            <template v-if="decision.basis">
                                {{ decision.basis.name }} · {{ decision.basis.style }} · 满级最高 {{ decision.basis.max.toFixed(1) }}
                                · 合格线 {{ decision.basis.line?.toFixed(1) ?? '—' }}
                            </template>
                            <p v-if="report.missing.length">待完善 · {{ report.missing.join('、') }}</p>
                            <UiButton size="small" @click="mode='inventory';view='competition'">查看仓库竞争力</UiButton>
                        </details>
                    </div>
                    <UiSegmentedControl v-if="mode === 'inventory'" v-model="view" class="views" label="仓库鉴定" :options="views" />
                    <EnhancementPlan v-if="planned" v-show="mode==='planning'" :key="'plan'+account"
                        :review="review" :item="current" :sets="setOptions" @choose="viewStep" />
                    <ArtifactPotential v-if="active && mode!=='planning'" :key="account" :item="current" :characters="scoreCharacterOptions" :analysis="analysis" />
                </div>
            </section>
            <div v-else class="cx-panel empty"><i-ep-box aria-hidden="true" /><span>暂无数据</span></div>
        </div>
    </div>
</template>

<style scoped>
.appraisal { max-width:1520px; margin-inline:auto; }
.desk-title, .desk-title h1, .piece-name, .pager, .counts { display:flex; align-items:center; gap:10px; }
.desk-title { margin:0 0 14px; color:var(--cx-dim); font-size:13px; }
.desk-title h1 { font-size:21px; color:var(--cx-letter); }
.desk-title svg { color:var(--cx-gold); }
.desk-title { flex-wrap:wrap; }
.desk-title > span:first-of-type { margin-right:auto; }
.counts span { margin:0 0 0 auto; }
.desk-title .analyze svg { color:inherit; }
.desk-title progress { max-width:22%; accent-color:var(--cx-gold); }
.report-item { min-width:0; }
.batch-result { display:flex; flex-wrap:wrap; justify-content:space-between; padding:9px 6px 1px; color:var(--cx-dim); font-size:13px; }
.batch-result b { color:var(--cx-gold); }
[role="alert"] { color:var(--cx-up); }
.desk-title {scroll-margin-top:62px}
.report-item:has(.batch-result) {border:1px solid var(--cx-border);background:var(--cx-step);padding:3px 3px 6px;border-radius:12px}
.pills,.actions,.summary,.line {display:flex;gap:8px;align-items:center;flex-wrap:wrap}
.summary {margin-bottom:12px}
.summary button {border-radius:18px;min-height:36px}
.strategy {margin-left:auto}
.decision,.extra {font-size:13px;color:var(--cx-dim);line-height:1.9}
.decision {background:var(--cx-step);padding:10px 14px;margin-bottom:14px;border-radius:10px}
.line strong {color:var(--cx-gold);font-size:16px}
.actions {margin-left:auto}
summary {cursor:pointer}
.extra .filters {grid-template-columns:repeat(2,minmax(0,1fr))}
.extra[open] {overflow:auto;max-height:32vh}
.compact .pills {flex-wrap:nowrap;overflow-x:auto;width:100%;gap:6px;padding-bottom:3px}
.pills button {flex-shrink:0}
.compact .summary {gap:2px}
.compact .strategy {margin-left:0;color:var(--cx-gold);padding-inline:6px}
.compact .actions {margin:0;flex-wrap:nowrap}
.desk { display:grid; grid-template-columns:340px minmax(0,1fr); align-items:start; gap:16px; }
.shelf { position:sticky; top:14px; padding:12px; }
.picker { display:flex; flex-direction:column; gap:10px; min-width:0; max-height:calc(100dvh - 122px); }
.filters { display:grid; grid-template-columns: 2fr 3fr; gap:8px; }
.filters :deep(.select-trigger) { min-width:0; width:100%; min-height:40px; }
.counts, .pager { color:var(--cx-dim); font-size:13px; font-variant-numeric:tabular-nums; }
.counts { min-height:30px; padding-inline:3px; }
.pager { justify-content:space-between; }
.pager button, .desk-title button { min-height:40px; }
.pieces { min-height:0; display:grid; grid-template-columns:minmax(0,1fr); align-content:start; grid-auto-rows:max-content; gap:12px; overflow:auto; padding:4px; overscroll-behavior:contain; }
.pieces :deep(.selected) { background:var(--cx-step); }
.empty { display:grid; justify-items:center; align-content:center; gap:14px; min-height:240px; color:var(--cx-dim); }
.empty svg { font-size:42px; }
.appraisal-result { scroll-margin-top:14px; }
.appraisal-result :deep(.ui-segment[data-state="checked"]:hover) {
    background:var(--cx-gold);
    color:var(--cx-gold-on);
}
.compact .appraisal-result :deep(.piece-stats) { display:none; }
.appraisal-result > header { justify-content:space-between; }
.piece-name span { color:var(--cx-dim); font-size:13px; }
.modes :deep(button) { min-height:38px; padding-inline:17px; font-size:14px; }
.views { margin:2px 0 14px; }
.compact .desk { grid-template-columns:minmax(0,1fr); gap:12px; }
.compact .desk-title { margin-bottom:8px;gap:6px; }
.compact .desk-title button {padding-inline:9px}
@media(max-width:480px) {
    .compact .desk-title:has(.adjust) > span:first-of-type {display:none}
    .compact .desk-title .adjust {margin-right:auto}
}
.compact .appraisal-result {scroll-margin-top:56px}
.compact .modes :deep(button) {padding-inline:4px;font-size:13px}
.compact .modes { display:flex; flex:1; }
.compact .modes :deep(button), .compact .views :deep(button) { flex:1; min-height:40px; }
@media(max-width:767px) {
    .appraisal { padding:8px 0 18px; }
    .views { display:flex; }
    .picker { max-height:70dvh; }
    .counts { min-height:40px; }
}
</style>
