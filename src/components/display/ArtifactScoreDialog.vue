<template>
    <UiDialog :model-value="modelValue" @update:model-value="emit('update:modelValue', $event)"
        :title="dynamicResult ? '圣遗物详情 · 动态伤害 / 喵喵评分' : '圣遗物详情 · 喵喵评分'" width="min(1020px, 95vw)" top="6vh">
        <p v-if="rankingState.error" role="alert">评分失败：{{ rankingState.error }}</p>
        <p v-else-if="item && rankingState.pending" role="status">{{ loadingMessage }}</p>
        <div v-else-if="item && ranking" class="score-dialog">
            <section v-if="context" class="dynamic-detail"><h3>{{ context.label || context.name }} · 动态伤害评分</h3>
                <UiButton @click="emit('dynamic')">{{ dynamicResult ? '查看动态评分条件与参照' : '启用动态伤害评分' }}</UiButton>
                <dl v-if="dynamicRow"><dt>动态替换效率 / 70</dt><dd>{{ dynamicRow.score?.toFixed(2) ?? '不可定义' }}</dd><dt>单件替换伤害提升</dt><dd>{{ dynamicRow.replacementPercent===null?'不可定义':(dynamicRow.replacementPercent*100).toFixed(2)+'%' }}</dd><dt>Shapley 增量伤害</dt><dd>{{ dynamicRow.shapleyDamage.toFixed(2) }}</dd><dt>整套参照增伤分 / 350</dt><dd>{{ dynamicResult.score?.toFixed(2) ?? '不可定义' }} · 基准 {{ dynamicResult.basis }} · 未证明全局最优</dd></dl>
            </section>
            <div class="score-layout">
                <section class="piece-details">
                    <div class="piece-heading">
                        <img :src="piece?.url" alt="圣遗物" />
                        <div><h2>{{ locale[piece?.text] || item.setName }}</h2><p>{{ locale[set?.nameLocale] }} · {{ positionLabel }} · {{ item.star }}星 · +{{ item.level }}</p></div>
                    </div>
                    <div class="score-overview">
                        <div><span>喵喵普通评分</span><strong class="miao-score" :data-grade="ranking.grade">{{ ranking.score.toFixed(1) }} <small>{{ ranking.grade }}</small></strong></div>
                        <div v-if="details"><span>{{ inspection.label || inspection.name }} · 喵喵评分</span><strong class="miao-score" :data-grade="details.grade">{{ details.score.toFixed(1) }} <small>{{ details.grade }}</small></strong></div>
                        <p v-else-if="detailsState.error" role="alert">评分失败：{{ detailsState.error }}</p>
                        <p v-else-if="detailsState.pending" role="status">{{ loadingMessage }}</p>
                    </div>
                    <UiButton v-if="context" size="small" @click="rankName = ''">查看当前角色：{{ context.label || context.name }}</UiButton>
                    <table class="stat-table">
                        <thead><tr><th>详细词条</th><th>得分贡献</th></tr></thead>
                        <tbody>
                            <tr class="main-stat"><td :class="{ recommended: highlightedMainStat(item, highlightedTags) }"><small>主词条</small>{{ displayedTag(item.mainTag.name, item.mainTag.value) }}</td><td>{{ details ? details.main.toFixed(1) : '—' }}</td></tr>
                            <tr v-for="(tag, index) in item.normalTags" :key="index" :class="{ effective: details?.subs[index]?.score > 0 }">
                                <td :class="{ recommended: highlightedTags.includes(tag.name) }">{{ displayedTag(tag.name, tag.value) }}<ArtifactUpgradeCount :count="hits[index]" /></td><td>{{ details ? details.subs[index].score.toFixed(1) : '—' }}</td>
                            </tr>
                        </tbody>
                    </table>
                    <div v-if="context && build" class="build-summary">
                        <span>{{ context.label || context.name }} · 喵喵总分</span>
                        <strong class="miao-score" :data-grade="build.grade">{{ build.total === null ? '—' : build.total.toFixed(1) }} <small>{{ build.grade }}</small></strong>
                    </div>
                </section>
                <section class="rankings">
                    <div class="ranking-heading"><h3>角色评分排名</h3><span>{{ ranking.characters.length }} 名</span></div>
                    <UiInput v-model="search" type="search" placeholder="搜索角色" aria-label="搜索评分角色" />
                    <div class="ranking-list">
                        <UiButton v-for="entry in visibleRanking" :key="entry.name" class="ranking-row"
                            :class="{ selected: (rankName || (!context && ranking.characters[0]?.name)) === entry.name }"
                            :aria-label="`查看${entry.name}评分`" @click="rankName = entry.name">
                            <span class="rank-number">{{ entry.rank }}</span>
                            <img v-if="portraits[entry.name]" :src="portraits[entry.name]" alt="" loading="lazy" />
                            <span class="rank-name">{{ entry.name }}</span><strong class="miao-score" :data-grade="entry.grade">{{ entry.score.toFixed(1) }}</strong><span class="rank-grade miao-score" :data-grade="entry.grade">{{ entry.grade }}</span>
                        </UiButton>
                    </div>
                </section>
            </div>
        </div>
        <template #footer><div class="score-actions"><UiButton v-if="context && item" @click="emit('replace')">更换此部位圣遗物</UiButton><UiButton @click="emit('update:modelValue', false)">关闭</UiButton></div></template>
    </UiDialog>
</template>

<script setup>
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiInput from '@/components/ui/UiInput.vue'
import { computed, ref, watch } from 'vue'
import { displayedTag, displayedUpgradeHits } from '@/utils/artifacts'
import { scoreContextHighlights, highlightedMainStat } from '@/utils/character-artifact-highlights'
import ArtifactUpgradeCount from './ArtifactUpgradeCount.vue'
import sets from '@/assets/_gen_artifact'
import characters from '@/assets/_gen_character'
import locale from '@/i18n/generated/zh-cn.json'
import { rankingContext } from '@/algorithms/artifact-score/score.mjs'
import { useMarksBuild, useMarksRanking, useMarksDetails } from '@/native/use-marks.mjs'
import { calculationState } from '@/store/calculation-history'

const props = defineProps({ modelValue: Boolean, item: Object, context: Object, dynamicResult: Object, initialCharacter: { type: String, default: '' }, equipped: { type: Array, default: () => [] } })
const emit = defineEmits(['update:modelValue', 'replace', 'dynamic'])
const rankName = ref(props.initialCharacter), search = ref('')
watch(() => [props.modelValue, props.item?.id, props.initialCharacter], () => { rankName.value = props.initialCharacter; search.value = '' })
const dynamicRow=computed(()=>props.dynamicResult?.rows[['flower','feather','sand','cup','head'].indexOf(props.item?.position)])
const set = computed(() => sets[props.item?.setName])
const hits = computed(() => props.item ? displayedUpgradeHits(props.item) : [])
const piece = computed(() => set.value?.[props.item?.position])
const positionLabel = computed(() => ({ flower: '生之花', feather: '死之羽', sand: '时之沙', cup: '空之杯', head: '理之冠' }[props.item?.position]))
const inspectedItem = () => props.modelValue ? props.item : null
const loadingMessage = computed(() => calculationState.active ? '正在等待后台配装完成' : '正在加载评分')
const rankingState = useMarksRanking(inspectedItem)
const ranking = computed(() => rankingState.value.value)
const visibleRanking = computed(() => ranking.value?.characters.map((e, i) => ({ ...e, rank: i + 1 })).filter(e => e.name.includes(search.value.trim())))
const inspection = computed(() => rankName.value ? rankingContext(rankName.value) : props.context || rankingContext(ranking.value?.characters[0]?.name || ''))
const highlightedTags = computed(() => scoreContextHighlights(inspection.value))
const detailsState = useMarksDetails(() => ranking.value ? inspectedItem() : null, inspection, () => !rankName.value && props.context ? props.equipped : [])
const details = computed(() => detailsState.value.value)
const build = useMarksBuild(computed(() => props.equipped), computed(() => props.modelValue ? props.context : null))
const portraits = Object.fromEntries(Object.values(characters).map(c => [locale[c.nameLocale], c.splash || c.avatar]))
</script>

<style scoped>
.score-actions { display: flex; justify-content: flex-end; gap: 8px; }
.stat-table td.recommended { color: var(--cx-stat-gold); }
.dynamic-detail{margin-bottom:20px}.dynamic-detail dl{display:grid;grid-template-columns:180px 1fr;gap:8px;font-size:13px}.dynamic-detail dd{margin:0}.dynamic-detail dt{color:var(--cx-dim)}

.score-dialog{color:var(--cx-letter);max-height:calc(88vh - 160px);padding-right:8px}.score-layout{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:32px}
.piece-heading{display:flex;align-items:center;gap:16px}.piece-heading img{width:76px;height:76px;object-fit:contain;background:#d5a34f;border-radius:12px}.piece-heading h2{font-size:19px;margin:0 0 8px}.piece-heading p{font-size:12px;color:var(--cx-dim);margin:0;line-height:1.6}
.score-overview{display:flex;gap:32px;background:var(--cx-step);padding:16px;margin:20px 0 12px;border-radius:8px}.score-overview span,.build-summary>span{display:block;font-size:13px}.score-overview strong,.build-summary strong{display:block;font-size:29px;margin-top:6px;color:var(--cx-gold)}.score-overview small,.build-summary small{font-size:17px;margin-left:5px}
.stat-table{width:100%;border-collapse:collapse;font-size:14px}.stat-table th,.stat-table td{padding:11px 8px;text-align:left;border-bottom:1px solid var(--cx-step-2)}.stat-table th:last-child,.stat-table td:last-child{text-align:right}.stat-table th{font-weight:400;color:var(--cx-dim)}.main-stat{font-weight:600}.main-stat small{display:block;font-size:11px;font-weight:400;margin-bottom:4px;color:var(--cx-dim)}.effective td:last-child{color:var(--cx-green, #3a8b63)}
.build-summary{border-top:1px solid var(--cx-step-2);margin-top:18px;padding-top:14px}
.ranking-heading{display:flex;justify-content:space-between;align-items:center;margin-bottom:12px}.ranking-heading h3{margin:0;font-size:16px}.ranking-heading span{font-size:12px;color:var(--cx-dim)}.ranking-list{max-height:440px;overflow:auto}.ranking-row{width:100%;justify-content:flex-start;border-radius:0;display:flex;align-items:center;gap:10px;padding:8px 10px;border:0;border-bottom:1px solid var(--cx-step-2);background:transparent;color:inherit;cursor:pointer;text-align:left;font:inherit}.ranking-row:hover,.ranking-row.selected{background:var(--cx-step)}.ranking-row:focus-visible{outline:2px solid var(--cx-gold);outline-offset:-2px}.rank-number{width:24px;font-size:12px;color:var(--cx-dim)}.ranking-row img{width:38px;height:40px;object-fit:contain}.rank-name{flex:1;font-size:14px}.rank-grade{font-size:12px;min-width:30px;color:var(--cx-gold)}
@media(max-width:700px){.score-layout{grid-template-columns:1fr;gap:20px}.ranking-list{max-height:300px}.score-overview{gap:24px}}
@media(max-height:800px){.piece-heading img{width:60px;height:60px}.score-overview{padding:12px;margin:14px 0 10px}.score-overview strong{font-size:26px}.stat-table th,.stat-table td{padding:8px}.ranking-list{max-height:calc(88vh - 280px)}}
</style>

<style scoped src="../../styles/artifact-score.css"></style>
