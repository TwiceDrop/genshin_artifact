<script setup>
import { computed, ref, watch } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import CompetitionSettings from './CompetitionSettings.vue'
import { useMatchWorker, setLabels } from './artifact-matching'
import { modes, pools, num, positions, options, useCompetition } from './artifact-competition'
import { percent } from './score-percent'
import { artifactTags } from '@/constants/artifact'
import { displayedTagParts } from '@/utils/artifacts'

const props = defineProps({ item:Object })
const { account, input, items, settings, save } = useCompetition()
const { result, progress, error, run, cancel } = useMatchWorker(0)
const draft = ref(null), profileId = ref(''), query = ref(''), order = ref('chance')
const expanded = ref(null), onlyBetter = ref(false), limit = ref(20)
const fmt = value => value == null ? '—' : percent(value)
const stat = t => displayedTagParts(t.name,t.value).join(' +')
const caption = a => setLabels[a.setName] + ' · ' + positions[a.position] + ' +' + a.level
const range = pair => pair[0] === pair[1] ? pair[0] : pair.join('–')
const gap = n => n == null ? '未设置' : n < 0 ? '缺少 ' + -n + ' 件' : n > 0 ? '富余 ' + n + ' 件' : '已满足'
const request = computed(() => ({ ...input.value, id:props.item.id, profileId:profileId.value }))
watch(account, () => { draft.value = null; profileId.value = '' })
watch(request, data => { expanded.value = null; onlyBetter.value = false; run(data) }, { deep:true, immediate:true })
watch([query,order], () => { limit.value = 20 })
const sorts = options({chance:'达标概率',expectedRank:'期望排名',rank:'当前排名',bestRank:'最佳排名',beatBest:'超越最佳',freeDominant:'全面更优空闲件数'})
const rows = computed(() => result.value.rows.filter(r => (r.name + ' ' + r.style).includes(query.value.trim()))
    .sort((a,b) => Number(a[order.value] == null) - Number(b[order.value] == null)
        || (order.value.toLowerCase().endsWith('rank') ? 1 : -1) * (a[order.value]-b[order.value]) || a.expectedRank-b.expectedRank || b.expected-a.expected))
const row = computed(() => result.value?.rows?.find(r => r.id === profileId.value))
const scarcity = computed(() => result.value?.scarcity)
const competitors = computed(() => result.value.competitors.filter(r => !onlyBetter.value || row.value.dominantIds.includes(r.item.id)))
const owner = r => r.owner || '空闲'
function differences(item) {
    const values = a => Object.fromEntries([a.mainTag,...a.normalTags].map(t => [t.name,t.value]))
    const a = values(props.item), b = values(item)
    return [...new Set([...Object.keys(a),...Object.keys(b)])].map(key => {
        const delta = (b[key] || 0) - (a[key] || 0)
        return { key, text:artifactTags[key].chs + ' ' + (delta > 0 ? '+' : '') +
            (artifactTags[key].percentage ? (delta * 100).toFixed(1) + '%' : Number(delta.toFixed(2))), delta }
    })
}
function apply() {
    profileId.value = ''
    save(draft.value)
    draft.value = null
}
function configure() { draft.value = JSON.parse(JSON.stringify(settings.value)) }
</script>

<template>
    <div class="competition">
        <div class="toolbar">
            <UiButton v-if="profileId" size="small" @click="profileId = ''">‹ 竞争概览</UiButton>
            <span>{{ modes[settings.mode] }} · {{ pools[settings.pool] }} · 前 {{ settings.keep }} 件</span>
            <UiButton size="small" @click="configure">竞争设置</UiButton>
        </div>
        <div v-if="progress" class="toolbar">
            <progress :max="progress.total || 1" :value="progress.done" /> {{ progress.done }}/{{ progress.total }}
            <UiButton size="small" @click="cancel">取消</UiButton>
        </div>
        <div v-else-if="error" role="alert">{{ error }}</div>
        <UiButton v-else-if="!result" @click="run(request)">重新分析</UiButton>
        <div v-else-if="!scarcity">待核对</div>
        <div v-else-if="row" class="pool-details">
            <strong>{{ row.name }} · {{ row.style }}</strong>
            <div class="tags">
                <span>{{ row.useSet ? '套装内' : '全仓散件' }} · {{ row.mixed ? '综合比较' : row.separate ? '分开比较' : '同主词条' }}</span>
                <span>{{ row.fit }} · {{ row.main }}</span>
                <span>总储备 {{ row.stock }} · 可用 {{ row.total }}</span>
                <span v-if="row.allocation">本件分配给 {{ row.allocation }}</span>
                <span v-if="row.review">面板需求 · 待核对</span>
            </div>
            <div class="numbers">
                <div>当前评分<b>{{ num(row.current) }}</b></div><div>满级期望<b>{{ num(row.expected) }}</b></div>
                <div>动态合格线<b>{{ num(row.line) }}</b></div><div>当前分差<b>{{ num(row.gap) }}</b></div>
                <div>当前排名<b>{{ row.rank }}</b></div><div>期望排名<b>{{ num(row.expectedRank) }}</b></div>
                <div>最佳 / 最差<b>{{ row.bestRank }} / {{ row.worstRank }}</b></div><div>动态达标<b>{{ fmt(row.chance) }}</b></div>
            </div>
            <div class="tags">
                <span>同套同主第 {{ row.sameRank }}</span><span>套装内第 {{ row.setRank }}</span><span>散件第 {{ row.offRank }}</span>
                <span>更优 {{ row.better }} 件</span><span>空闲替代 {{ row.freeReplacements }} 件</span>
                <span>满级范围 {{ num(row.min) }}–{{ num(row.max) }}</span>
            </div>
            <strong>合格线依据</strong>
            <div class="tags">
                <span>第 {{ row.keep }} 名 {{ num(row.nth) }}</span><span>最低评分 {{ num(settings.minimum) }}</span>
                <span v-if="row.shortage" class="accent">储备不足</span>
            </div>
            <table>
                <thead><tr><th>成品排名</th><th>第 N 名评分</th><th>进入概率</th></tr></thead>
                <tbody>
                    <tr v-for="n in [...new Set([3,5,10,row.keep])]" :key="n"><td>前 {{ n }} 名</td>
                        <td>{{ num(n === row.keep ? row.nth : ({3:row.third,5:row.fifth,10:row.tenth})[n]) }}</td>
                        <td>{{ fmt(n === row.keep ? row.topN : ({3:row.top3,5:row.top5,10:row.top10})[n]) }}</td>
                    </tr>
                </tbody>
            </table>
            <table>
                <thead><tr><th>对比基准</th><th>评分</th><th>超越概率</th><th>期望增分</th></tr></thead>
                <tbody>
                    <tr v-for="[k,text] in [['Best','可用最佳'],['Idle','空闲最佳'],['Worn','当前穿戴']]" :key="k">
                        <td>{{ text }}</td><td>{{ num(row[k.toLowerCase()]) }}</td><td>{{ fmt(row['beat'+k]) }}</td><td>{{ num(row['gain'+k]) }}</td>
                    </tr>
                </tbody>
            </table>
            <strong>同套同主全面替代</strong>
            <div v-if="row.review">待核对</div>
            <div v-else class="tags">
                <span>全面更优 {{ row.dominant }} 件</span><span>可用 {{ row.availableDominant }} 件</span><span>可用空闲 {{ row.freeDominant }} 件</span>
                <span>覆盖最高分结果 {{ row.bestDominant }} 件</span>
                <span>覆盖全部强化结果 {{ row.ceilingDominant }} 件</span>
            </div>
            <div class="toolbar">
                <strong>竞争成品 · {{ competitors.length }}</strong>
                <UiCheckbox v-if="!row.review" v-model="onlyBetter">仅看全面更优</UiCheckbox>
            </div>
            <div class="list">
                <div v-for="r in competitors" :key="r.item.id">
                    <UiButton class="competitor-row" @click="expanded = expanded === r.item.id ? null : r.item.id">
                        <span>{{ r.available ? '第 ' + r.rank + ' 名' : '占用' }} · {{ caption(r.item) }} · {{ stat(r.item.mainTag) }}
                            <small>{{ owner(r) }} {{ r.allocation ? ' · 分配给' + r.allocation : '' }} {{ row.bestIds.includes(r.item.id) ? ' · 覆盖最高分结果' : row.dominantIds.includes(r.item.id) ? ' · 全面更优' : '' }}</small></span>
                        <b>{{ num(r.score) }}</b>
                    </UiButton>
                    <div v-if="expanded === r.item.id" class="stat-diff">
                        <b>#{{ r.item.id }}</b> {{ r.item.normalTags.map(stat).join(' · ') }}
                        <div class="tags"><span v-for="d in differences(r.item)" :key="d.key" :class="{accent:d.delta>0}">{{ d.text }}</span></div>
                    </div>
                </div>
            </div>
            <strong>同类型胚子 · 满级期望排名</strong>
            <details v-for="s in result.seeds" :key="s.item.id" class="seed">
                <summary>第 {{ s.seedRank }} 名 · +{{ s.item.level }} · {{ owner(s) }} · 期望 {{ num(s.expected) }} · 达标 {{ fmt(s.chance) }}</summary>
                <p>#{{ s.item.id }} · {{ s.item.normalTags.map(stat).join(' · ') }}</p>
                <div class="tags">
                    <span>初始有效 {{ range(s.initial) }}</span><span>有效强化 {{ range([s.upgrades,s.maxUpgrades]) }}</span><span>剩余 {{ s.remaining }} 次</span>
                    <span>最高 {{ num(s.max) }}</span><span>超越最佳 {{ fmt(s.beatBest) }}</span>
                    <span>期望增分 {{ num(s.gainBest) }}</span><span>达标或潜在适配 {{ s.scope }} 人</span>
                </div>
            </details>
        </div>
        <template v-else>
            <div class="numbers">
                <div>同套同主<b>{{ scarcity.total }}</b></div><div>满级成品<b>{{ scarcity.finished }}</b></div>
                <div>未满级胚子<b>{{ scarcity.seeds }}</b></div><div>空闲成品<b>{{ scarcity.idle }}</b></div>
                <div>已穿戴<b>{{ scarcity.worn }}</b></div><div>空闲总数<b>{{ scarcity.free }}</b></div>
                <div>角色达标成品<b>{{ scarcity.qualified }}</b></div><div>实际需求<b>{{ scarcity.demand }}</b></div>
            </div>
            <div class="tags">
                <span>需求角色 {{ scarcity.actors }} 人</span><span>储备目标 · {{ gap(scarcity.gap) }}</span>
                <span v-if="result.freeDominant != null">全面更优空闲替代 {{ result.freeDominant }} 件</span>
                <span v-else>全面替代 · 待核对</span>
                <span>当前穿戴 · {{ owner(result) }}</span>
                <span v-if="result.allocation">本件分配给 {{ result.allocation }}</span>
            </div>
            <div v-for="(rule,i) in scarcity.rules" :key="i" class="tags">
                <span>{{ setLabels[rule.set] || '全部套装' }} · {{ positions[rule.slot] || '全部部位' }} · {{ artifactTags[rule.main]?.chs || '全部主词条' }}</span>
                <span>{{ rule.tags.map(k => artifactTags[k].chs).join('、') }}</span>
                <span>空闲 {{ rule.available }} / {{ rule.reserve }} · {{ gap(rule.gap) }}</span>
            </div>
            <div class="union">至少一名角色达到动态合格线 <b>{{ fmt(result.probability) }}</b></div>
            <div class="toolbar">
                <UiInput v-model="query" type="search" placeholder="搜索角色或流派" />
                <UiSelect v-model="order" :options="sorts" label="竞争排序" />
            </div>
            <div class="list">
                <div class="head"><span>角色 · 流派</span><span>当前排名</span><span>期望排名</span><span>合格线</span><span>达标概率</span></div>
                <UiButton v-for="r in rows.slice(0,limit)" :key="r.id" class="competition-row" @click="profileId = r.id">
                    <span>{{ r.name }}<small>{{ r.style }} · {{ r.useSet ? '套装' : '散件' }}</small></span>
                    <span>{{ r.rank }}<small>{{ num(r.current) }} 分</small></span>
                    <span>{{ num(r.expectedRank) }}<small>{{ num(r.expected) }} 分</small></span>
                    <span>{{ num(r.line) }}<small v-if="r.shortage">储备不足</small></span>
                    <b>{{ fmt(r.chance) }}<small>最高 {{ num(r.max) }}</small></b>
                </UiButton>
            </div>
            <span v-if="!rows.length">暂无数据</span>
            <UiButton v-if="rows.length > limit" @click="limit += 20">显示更多 · {{ rows.length-limit }}</UiButton>
            <details>
                <summary>无全面替代的流派</summary>
                <div class="tags">
                    <span v-for="r in result.rows.filter(r => r.dominant === 0)" :key="r.id">{{ r.name }} · {{ r.style }}</span>
                </div>
            </details>
        </template>
        <span v-if="result?.invalid">词条与强化等级不符，无法分析 · {{ result.invalid }}</span>
        <UiDialog v-if="draft" :model-value="true" title="竞争设置" width="700px" @update:model-value="draft = null">
            <CompetitionSettings :items="items" :draft="draft" />
            <template #footer>
                <UiButton @click="draft = null">取消</UiButton>
                <UiButton class="save-competition" variant="primary" @click="apply">保存</UiButton>
            </template>
        </UiDialog>
    </div>
</template>
<style scoped>
.competition,.pool-details,.list { display:grid; grid-template-columns:minmax(0,1fr); gap:14px; }
.list { gap:5px; }
.tags,.toolbar,.union,.competitor-row { display:flex; flex-wrap:wrap; align-items:center; gap:8px 12px; }
.tags { color:var(--cx-dim); }
.toolbar,.union,.competitor-row { justify-content:space-between; }
.toolbar input,.toolbar progress { flex:1; }
.toolbar :deep([role=combobox]) { max-width:150px; }
.union,.numbers { padding:14px; border-radius:10px; background:var(--cx-step); }
.union { background:var(--cx-picked); }
.union b { font-size:20px; }
.numbers { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:14px 4px; text-align:center; color:var(--cx-dim); }
.numbers b { display:block; font-size:17px; color:var(--cx-letter); margin-top:3px; }
.accent,.union b,.competition-row b,.competitor-row b,summary { color:var(--cx-gold); }
.head,.competition-row { display:grid; grid-template-columns:minmax(0,2.5fr) repeat(4,minmax(0,1fr)); gap:5px; align-items:center; text-align:right; padding:8px 10px; }
.competition-row,.competitor-row { width:100%; box-sizing:border-box; font-weight:500; }
.head,small { color:var(--cx-dim); font-size:12px; }
small { display:block; margin-top:3px; }
.competitor-row,.head span:first-child,.competition-row span:first-child { text-align:left; overflow-wrap:anywhere; }
.stat-diff,.seed { padding:10px; line-height:1.65; background:var(--cx-step); border-radius:10px; }
summary { cursor:pointer; }
table { width:100%; text-align:right; border-collapse:collapse; }
td,th { padding:6px 0; border-bottom:1px solid var(--cx-step-2); }
td:first-child,th:first-child { text-align:left; }
progress { accent-color:var(--cx-gold); }
@media(max-width:640px) {
    .numbers { padding:12px 4px; font-size:12px; }
    .numbers b { font-size:15px; }
    .head,.competition-row { grid-template-columns:repeat(4,minmax(0,1fr)); text-align:center; padding:7px 3px; font-size:12px; }
    .head span:first-child { display:none; }
    .competition-row span:first-child { grid-column:1/-1; font-weight:600; padding-left:6px; }
    .competition-row span:first-child small { display:inline; margin-left:8px; }
    .union { padding:10px; }
}
</style>
