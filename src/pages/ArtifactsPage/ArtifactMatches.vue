<script setup>
import ArtifactDepth from './ArtifactDepth.vue'
import { computed, inject, ref, watch } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiMultiSelect from '@/components/ui/UiMultiSelect.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import ScoreDistribution from './ScoreDistribution.vue'
import ArtifactProfileEditor from './ArtifactProfileEditor.vue'
import { artifactTags } from '@/constants/artifact'
import { displayedTagParts } from '@/utils/artifacts'
import { selectProfiles } from '@/algorithms/artifact-match.mjs'
import { percent } from './score-percent'
import { names, setLabels, slots, useMatchWorker } from './artifact-matching'

const props = defineProps({ item: Object })
const catalog = inject('artifactMatch')
const desk = inject('appraisalCompetition',null)
const training = computed(()=>desk?.people.value.length ? desk.people.value : null)
const choices = object => Object.entries(object).map(([value,label]) => ({ value,label }))
const scopes = choices({ all:'全部角色', owned:'已拥有角色', preset:'已有预设', manual:'手动选择', focus:'重点培养' })
const sorts = choices({ relevance:'综合适配', current:'当前评分', expected:'满级期望', max:'理论最高', chance:'达标概率', rank:'套装适配' })
const filters = choices({ all:'全部流派', usable:'当前可用', potential:'潜在适配', set:'套装适配', off:'仅散件', fourth:'补出有效词条' })
const scope = ref('all'), picked = ref([]), order = ref('relevance'), view = ref('all'), search = ref('')
const focus = computed(() => catalog.preferences.favorites)
const selected = ref(''), edit = ref(null), limit = ref(24)
const scopeNames = computed(() => ({ owned: catalog.owned, focus: focus.value, manual: picked.value })[scope.value] || [])
const profiles = computed(() => training.value ? desk.input.value.profiles : selectProfiles(catalog.profiles, scope.value, scopeNames.value))
const pending = computed(() => catalog.missing.filter(p => training.value ? training.value.includes(p.name) : scope.value === 'all' ||
    (scope.value === 'preset' ? catalog.presetNames.includes(p.name) : scopeNames.value.includes(p.name))))
const { run, result, error, progress, cancel } = useMatchWorker()
const request = computed(() => ({ item: props.item, set: setLabels[props.item.setName], profiles: profiles.value }))
watch(request, value => { if (value.profiles.length) run(value); else { cancel(); result.value = { rows:[], count:0, current:0,
    potential:0, setCount:0, offCount:0, probability:0 } } }, { deep:true, immediate:true })
watch([view, scope, search, order], () => { limit.value = 24 })
watch(() => catalog.key, () => { selected.value = ''; edit.value = null; picked.value = [] })

const visible = computed(() => {
    const relevant = r => r.eligible && (r.chance > 0 || r.current >= r.target)
    const tier = r => relevant(r) ? 2 : r.eligible ? 1 : 0
    const setUsers = new Set(result.value.rows.filter(r => relevant(r) && r.rank > 1).map(r => r.name))
    return result.value.rows.filter(r => {
        if (!(r.name + ' ' + r.style).includes(search.value.trim())) return false
        if (view.value === 'all') return true
        if (!relevant(r)) return false
        if (view.value === 'usable') return r.current >= r.target
        if (view.value === 'potential') return r.current < r.target
        if (view.value === 'fourth') return r.fourth.some(f => f.effective)
        return view.value === 'off' ? r.rank === 1 && !setUsers.has(r.name) : r.rank > 1
    }).sort((a,b) => order.value === 'relevance'
        ? tier(b)-tier(a) || b.chance-a.chance || b.rank-a.rank || b.expected-a.expected
        : b[order.value]-a[order.value] || tier(b)-tier(a) || b.expected-a.expected)
})
const row = computed(() => result.value?.rows.find(r => r.id === selected.value))
const profile = computed(() => profiles.value.find(p => p.id === selected.value))
const icons = new Map(names.map(n => [n.value,n.icon]))
const statName = name => artifactTags[name].chs
const statText = tag => displayedTagParts(tag.name,tag.value).join(' +')
const mainGroups = { first:'首选', optional:'可选', conditional:'条件适用' }
const setGroups = { best:'推荐四件套', alternatives:'可选四件套', pairs:'2+2 套装池' }
function toggle(name) {
    const next = focus.value.includes(name) ? focus.value.filter(n => n !== name) : [...focus.value,name]
    catalog.save({ favorites: next })
    if (scope.value === 'focus' && !next.includes(name)) selected.value = ''
}
function saved(id) {
    edit.value = null
    selected.value = id
    if (!profiles.value.some(p => p.id === id)) scope.value = 'all'
}
function resetProfile() {
    const changes = { ...catalog.preferences.changes }
    delete changes[selected.value]
    if (profile.value.custom) selected.value = ''
    catalog.save({ changes })
}
</script>

<template>
    <div class="match">
        <div class="piece-stats">
            <span v-for="tag in item.normalTags" :key="tag.name">{{ statText(tag) }}</span>
        </div>
        <template v-if="progress">
            <div class="line">
                <progress :value="progress.done" :max="progress.total" /> {{ progress.done }} / {{ progress.total }}
                <UiButton size="small" @click="cancel">取消</UiButton>
            </div>
        </template>
        <div v-else-if="error" role="alert">{{ error }}</div>
        <UiButton v-else-if="!result" @click="run(request)">重新分析</UiButton>
        <div v-else-if="row && profile" class="match-details">
            <div class="line">
                <UiButton size="small" @click="selected = ''">‹ 全部流派</UiButton>
                <img :src="icons.get(row.name)" alt="" /><strong>{{ row.name }} · {{ row.style }}</strong>
                <UiButton size="small" :variant="focus.includes(row.name) ? 'primary' : 'outline'"
                    @click="toggle(row.name)">重点培养</UiButton>
            </div>
            <div class="line">
                <ArtifactDepth :item="item" :profile="profile" />
                <UiButton size="small" @click="edit = { profile, adding:false }">编辑流派</UiButton>
                <UiButton size="small" @click="edit = { profile, adding:true }">新增流派</UiButton>
                <UiButton v-if="catalog.preferences.changes[row.id]" size="small" @click="resetProfile">
                    {{ profile.custom ? '删除流派' : '恢复默认' }}
                </UiButton>
                <span v-if="profile.objective">{{ profile.objective }}</span>
                <span v-if="profile.options?.weaponName">{{ profile.options.weaponName }} {{ profile.options.weaponAffix ? '精' + profile.options.weaponAffix : '' }}</span>
                <span v-if="profile.options?.cons != null">{{ profile.options.cons }} 命</span>
                <span v-if="profile.minRecharge > 1">充能 ≥ {{ percent(profile.minRecharge) }}</span>
                <span v-if="profile.minMastery > 0">精通 ≥ {{ profile.minMastery }}</span>
            </div>
            <div class="metrics">
                <div>当前<b>{{ row.current.toFixed(1) }}</b></div>
                <div>满级期望<b>{{ row.expected.toFixed(1) }}</b></div>
                <div>理论最低<b>{{ row.min.toFixed(1) }}</b></div>
                <div>理论最高<b>{{ row.max.toFixed(1) }}</b></div>
                <div><span>≥ {{ row.target }}</span><b>{{ percent(row.chance) }}</b></div>
            </div>
            <strong>适配原因</strong>
            <div class="line">
                <span>{{ setLabels[item.setName] }} · {{ row.rank === 1 ? '套装收益较低 · 散件' : row.set }}</span>
                <span>{{ statName(item.mainTag.name) }} · {{ row.main }}</span>
                <span>有效副词条 {{ row.effective }} 条</span>
                <span>有效强化 {{ row.upgrades }}<template v-if="row.maxUpgrades !== row.upgrades">–{{ row.maxUpgrades }}</template> 次</span>
            </div>
            <div class="line">
                <span>下一次有效概率 {{ percent(row.effectiveChance) }}</span>
                <span>剩余有效强化期望 {{ row.expectedHits.toFixed(2) }} 次</span>
                <span>期望增分 {{ (row.expected - row.current).toFixed(1) }}</span>
            </div>
            <div v-if="row.fourth.length" class="line">第四词条
                <span v-for="f in row.fourth" :key="f.name" :class="{ good: f.effective }">
                    {{ statName(f.name) }} {{ percent(f.probability) }} · {{ f.effective ? '有效' : '无效' }}
                </span>
            </div>
            <strong>评分明细 · {{ row.title }}</strong>
            <table>
                <thead><tr><th>词条</th><th>有效性</th><th>权重</th><th>贡献</th></tr></thead>
                <tbody>
                    <tr><td>{{ statText(item.mainTag) }}</td><td>{{ row.main }}</td><td>—</td><td>{{ row.mainScore.toFixed(1) }}</td></tr>
                    <tr v-for="tag in row.tags" :key="tag.name">
                        <td>{{ statText(tag) }}</td>
                        <td :class="{ good:tag.weight }">{{ tag.kind }}{{ tag.condition ? ' · ' + tag.condition : '' }}</td>
                        <td>{{ tag.weight }}</td><td>{{ tag.score.toFixed(1) }}</td>
                    </tr>
                </tbody>
            </table>
            <ScoreDistribution :result="row" />
            <details open>
                <summary>套装与主词条</summary>
                <p v-for="(label,key) in setGroups" :key="key"><b>{{ label }}</b> {{ profile[key].join('、') || '—' }}</p>
                <p v-for="(slot,key) in slots" :key="key"><b>{{ slot }}</b>
                    <template v-for="(title,type) in mainGroups" :key="type">
                        <span v-if="profile.mains[key][type].length">{{ title }} {{ profile.mains[key][type].map(statName).join('、') }}　</span>
                    </template>
                </p>
            </details>
        </div>
        <template v-else>
            <div class="selectors" :class="{training}">
                <UiSelect v-if="!training" v-model="scope" label="分析范围" :options="scopes" />
                <UiSelect v-model="view" label="适配范围" :options="filters" />
                <UiSelect v-model="order" label="适配排序" :options="sorts" />
                <UiInput v-model="search" type="search" placeholder="搜索角色或流派" />
            </div>
            <UiMultiSelect v-if="!training && scope === 'manual'" v-model="picked" label="选择角色" :options="names" />
            <UiMultiSelect v-if="!training && scope === 'focus'" :model-value="focus" label="选择重点培养角色" :options="names"
                @update:model-value="catalog.save({ favorites:$event })" />
            <div class="metrics">
                <div>适配角色数<b>{{ result.count }}</b></div>
                <div>当前可用<b>{{ result.current }}</b></div>
                <div>潜在适配<b>{{ result.potential }}</b></div>
                <div>套装适配<b>{{ result.setCount }}</b></div>
                <div>散件适配<b>{{ result.offCount }}</b></div>
                <div>至少一人达标<b>{{ percent(result.probability) }}</b></div>
            </div>
            <span v-if="result.ambiguous">已按可能的强化记录加权</span>
            <details v-if="pending.length">
                <summary>待完善 · {{ pending.length }}</summary>
                <div v-for="p in pending" :key="p.name" class="line pending">
                    <strong>{{ p.name }}</strong>{{ p.missing.map(k => slots[k] || k).join('、') }}
                    <UiButton size="small" @click="edit = { profile:p, adding:true }">新增流派</UiButton>
                </div>
            </details>
            <div class="list">
                <div class="head"><span>角色 · 流派</span><span>套装适配</span><span>当前</span><span>期望</span><span>最高</span><span>达标概率</span></div>
                <UiButton v-for="r in visible.slice(0,limit)" :key="r.id" class="match-row" @click="selected = r.id">
                    <span class="role"><img :src="icons.get(r.name)" alt="" loading="lazy" />
                        <span>{{ r.name }}<small>{{ r.style }}</small></span>
                    </span>
                    <span class="fit">{{ r.set }}<small>{{ r.main }}</small></span>
                    <span>{{ r.current.toFixed(1) }}</span><span>{{ r.expected.toFixed(1) }}</span>
                    <span>{{ r.max.toFixed(1) }}</span><span :class="{ good:r.eligible && r.chance }">{{ percent(r.chance) }}</span>
                </UiButton>
            </div>
            <UiButton v-if="visible.length > limit" @click="limit += 24">显示更多 · {{ visible.length - limit }}</UiButton>
        </template>
        <ArtifactProfileEditor v-if="edit" v-bind="edit" @close="edit = null" @save="saved" />
    </div>
</template>
<style scoped>
.match,.match-details { display:grid; gap:12px; grid-template-columns:minmax(0,1fr); }
.line,.piece-stats,.role { display:flex; align-items:center; gap:8px 14px; flex-wrap:wrap; }
.piece-stats { color:var(--cx-dim); }
.selectors.training {grid-template-columns:repeat(3,minmax(0,1fr))}
.selectors { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:8px; }
.metrics { display:grid; grid-template-columns:repeat(5,1fr) 1.4fr; border-radius:12px; padding:14px 0; text-align:center; background:var(--cx-step); color:var(--cx-dim); }
.metrics b { display:block; font-size:20px; margin-top:4px; color:var(--cx-letter); }
.metrics div:last-child b,.good,summary { color:var(--cx-gold); }
summary { cursor:pointer; font-weight:600; }
.pending { padding-block:6px; }
.head,.match-row { width:100%; display:grid; grid-template-columns:minmax(0,2.5fr) 1.3fr repeat(3,1fr) 1.2fr; gap:7px; padding:8px; box-sizing:border-box; text-align:right; align-items:center; }
.head { color:var(--cx-dim); font-size:12px; }
.head span:first-child,.role { text-align:left; }
.match-row { margin-bottom:5px; font-weight:500; font-variant-numeric:tabular-nums; }
.role { flex-wrap:nowrap; min-width:0; gap:10px; overflow-wrap:anywhere; }
small { display:block; color:var(--cx-dim); margin-top:2px; font-size:12px; }
img { width:34px; height:34px; border-radius:50%; background:var(--cx-picked); }
table { width:100%; text-align:right; border-collapse:collapse; }
td,th { padding:7px 2px; border-bottom:1px solid var(--cx-step-2); }
td:first-child,th:first-child { text-align:left; }
progress { flex:1; accent-color:var(--cx-gold); }
p { line-height:1.65; margin:6px 0; }
p b { color:var(--cx-dim); margin-right:8px; }
@media(max-width:680px) {
    .selectors,.selectors.training { grid-template-columns:repeat(2,minmax(0,1fr)); }
    .metrics { grid-template-columns:repeat(3,1fr); gap:10px 0; font-size:12px; }
    .metrics b { font-size:16px; margin:0; }
    .head,.match-row { grid-template-columns:minmax(0,1.6fr) repeat(3,1fr) 1.5fr; padding:7px 4px; font-size:12px; gap:3px; }
    .match-row { grid-template-rows:auto auto; }
    .role { grid-column:1/4; grid-row:1; }
    .role small { display:inline; margin-left:6px; }
    .head span:first-child { display:none; }
    .head span:nth-child(2),.fit { text-align:left; }
    .fit { grid-row:2; }
    .match-row span:nth-child(n+3) { grid-row:2; }
    img { width:26px; height:26px; }
}
</style>
