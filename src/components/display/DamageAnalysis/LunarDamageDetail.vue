<template>
    <div class="lunar-detail">
        <dl v-if="!state.archivedHarmony" class="stage-list">
            <div v-for="[key, label] in stages" :key="key">
                <dt>{{ label }}</dt><dd>{{ format(calculation[key]) }}</dd>
            </div>
            <div v-if="calculation.observed !== undefined"><dt>本次命中暴击占比</dt><dd>{{ format(calculation.observed * 100) }}%</dd></div>
        </dl>
        <div class="composition-sections">
            <section v-for="section in sections" :key="section.label" class="composition-region"
                :class="{ compact: section.columns.length <= 2 }">
                <h3>{{ section.label }}</h3>
                <div class="source-grid">
                    <template v-for="column in section.columns" :key="column.title">
                        <div v-if="state.archivedHarmony" class="themed-composition archive-column">
                            <header class="source-heading">{{ column.title }}</header>
                            <div v-for="row in column.rows" :key="row.name" class="archive-row">
                                <span>{{ row.name }}</span><strong>{{ format(row.value) }}</strong>
                            </div>
                        </div>
                        <damage-analysis-util v-else :title="column.title" :arr="column.rows" :precision="4" />
                    </template>
                </div>
            </section>
        </div>
        <section v-if="calculation.contributions" class="composition-region contributions">
            <h3>月笼谐奏 · 本角色贡献</h3>
            <div class="table-scroll" tabindex="0">
                <table><thead><tr><th>结算权重</th><th>额外固定伤害</th><th>排名前期望</th><th>排名后非暴击</th><th>排名后暴击</th><th>排名后期望</th></tr></thead>
                    <tbody><tr v-for="(entry, i) in calculation.contributions" :key="i">
                        <td>{{ format(entry.weight * 100) }}%</td><td>{{ format(entry.flat) }}</td>
                        <td>{{ format(entry.own.expectation) }}</td>
                        <td v-for="key in ['non_critical','critical','expectation']" :key="key">{{ format(entry.ranked[key]) }}</td>
                    </tr></tbody>
                </table>            </div>
            <details v-for="(entry, i) in calculation.contributions" :key="i">
                <summary>参与者贡献 · 权重 {{ format(entry.weight * 100) }}%</summary>
                <div class="table-scroll" tabindex="0">
                    <table><thead><tr><th>队伍位置</th><th>暴击率</th><th>排名前非暴击</th><th>排名前暴击</th><th>排名后期望</th></tr></thead>
                        <tbody><tr v-for="row in entry.members" :key="row.role">
                            <td>{{ row.role + 1 }} 号位</td><td>{{ format(row.cr * 100) }}%</td>
                            <td>{{ format(row.non_critical) }}</td><td>{{ format(row.critical) }}</td><td>{{ format(row.ranked.expectation) }}</td>
                        </tr></tbody>
                    </table>                </div>
            </details>
        </section>
    </div>
</template>

<script setup>
import {computed} from 'vue'
import DamageAnalysisUtil from './DamageAnalysisUtil.vue'
const props = defineProps({state: Object, calculation: Object})
const stages = [['base', '基础伤害'], ['mastery', '元素精通增伤'], ['amplified', '加成后本体'], ['flat', '固定伤害合计'], ['res', '抗性乘区'], ['elevation', '擢升乘区']]
const layout = [
    ['基础伤害', ['scaling','level','ratio','coefficient','baseFlat','veil','baseBonus']],
    ['伤害加成', ['em','bonus','commonBonus','independent']],
    ['额外固定伤害', ['flat','commonFlat','emRatio','def','defRatio']],
    ['暴击', ['critical','criticalDamage','familyCritical','familyCriticalDamage','moonCritical','moonCriticalDamage']],
    ['抗性与擢升', ['resistance','resMinus','elevation','commonElevation']],
]
const sections = computed(() => layout.map(([label, keys]) => ({
    label, columns: keys.map(key => props.state.groups[key]).filter(group => group?.rows.length),
})).filter(section => section.columns.length))
const format = value => value.toLocaleString('zh-CN', {maximumFractionDigits: 4})
</script>

<style scoped>
.archive-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    padding: 9px 11px;
    font-size: 13px;
}
.archive-row + .archive-row { border-top: 1px solid var(--cx-step); }
.contributions { margin-top: 18px; }
.table-scroll { max-width: 100%; overflow-x: auto; border: 1px solid var(--cx-step-2); border-radius: 10px; }
.table-scroll:focus-visible { outline: 2px solid var(--cx-gold); }
table { width: 100%; border-collapse: collapse; white-space: nowrap; font-size: 13px; }
th, td { padding: 8px 12px; text-align: right; }
th { background: var(--cx-step); }
tr + tr td { border-top: 1px solid var(--cx-step); }
summary { cursor: pointer; padding: 10px 0; color: var(--cx-gold); }
</style>
