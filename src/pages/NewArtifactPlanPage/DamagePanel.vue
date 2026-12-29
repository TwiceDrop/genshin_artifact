<template>
    <div :class="{ 'damage-feature': layout === 'feature' && tableData.length }">
        <!-- 计算器伤害卡用的大字布局：第一行（直伤或治疗）放大，其余反应行列在下面 -->
        <template v-if="layout === 'feature' && tableData.length">
            <div class="feature-result">
                <div class="feature-label">
                    {{ t('dmg.expect') }}
                    <span class="feature-tag" :class="{ 'direct-reaction-tag': isDirectDamageReaction(tableData[0].key) }">{{ tableData[0].name }}</span>
                    <slot name="actions" />
                </div>
                <div class="feature-number" :class="tableData[0].expectation.direction">{{ tableData[0].expectation.current }}</div>
                <div v-if="tableData[0].expectation.before !== null" class="feature-change">
                    <span>{{ tableData[0].expectation.before }} → {{ tableData[0].expectation.current }}</span>
                    <b :class="tableData[0].expectation.direction">{{ tableData[0].expectation.delta }}（{{ tableData[0].expectation.percent }}）</b>
                </div>
                <div class="feature-sub">
                    <div v-for="column in damageColumns.slice(1)" :key="column.key">
                        <span>{{ t(column.label) }}</span>
                        <b :class="tableData[0][column.key].direction"><template v-if="tableData[0][column.key].before !== null"><s>{{ tableData[0][column.key].before }}</s> → </template>{{ tableData[0][column.key].current }}</b>
                    </div>
                </div>
            </div>
            <table v-if="tableData.length > 1" class="feature-reactions">
                <thead><tr>
                    <th scope="col">{{ t('misc.type1') }}</th>
                    <th v-for="column in damageColumns" :key="column.key" scope="col">{{ t(column.label) }}</th>
                </tr></thead>
                <tbody><tr v-for="row in tableData.slice(1)" :key="row.key">
                    <th scope="row"><span :class="{ 'feature-tag direct-reaction-tag': isDirectDamageReaction(row.key) }">{{ row.name }}</span></th>
                    <td v-for="column in damageColumns" :key="column.key">
                        <s v-if="row[column.key].before !== null">{{ row[column.key].before }} →</s>
                        <b :class="row[column.key].direction">{{ row[column.key].current }}</b>
                    </td>
                </tr></tbody>
            </table>
        </template>
        <div v-else class="damage-table-wrap" tabindex="0" role="region" :aria-label="t('misc.dmg')">
            <table class="damage-table">
                <thead><tr>
                    <th scope="col">{{ t('misc.type1') }}</th>
                    <th v-for="column in damageColumns" :key="column.key" scope="col">{{ t(column.label) }}</th>
                </tr></thead>
                <tbody><tr v-for="row in tableData" :key="row.key">
                    <th scope="row">{{ row.name }}</th>
                    <td v-for="column in damageColumns" :key="column.key">
                        <span class="damage-values" :class="{ expected: column.key === 'expectation' && row[column.key].before === null }">
                        <span class="value-line">
                            <span v-if="row[column.key].before !== null" class="before-value">{{ row[column.key].before }} →</span>
                            <span class="damage-number" :class="row[column.key].direction">{{ row[column.key].current }}</span>
                        </span>
                        <span v-if="row[column.key].before !== null" class="change-line" :class="row[column.key].direction">
                            <span class="damage-number">{{ row[column.key].delta }}</span>
                            <span class="damage-number">（{{ row[column.key].percent }}）</span>
                        </span>
                        </span>
                    </td>
                </tr></tbody>
            </table>
        </div>
    </div>
</template>

<script>
import {sameHitBaseline} from '@/algorithms/single-result-comparison.mjs'
import { damageComparison } from '@/algorithms/damage-comparison.mjs'
import { visibleDamageReactionKeys, damageReactionLabel, isDirectDamageReaction } from '@/algorithms/reaction-labels.mjs'
import {useI18n} from "@/i18n/i18n";

export default {
    name: "DamageList",
    props: {
        analysisFromWasm: {},
        baseline: {},
        // table：原来的表格；feature：计算器伤害卡的大字布局
        layout: { type: String, default: "table" },
    },
    data: () => ({ damageColumns: [{ key: "expectation", label: "dmg.expect" }, { key: "critical", label: "dmg.crit" }, { key: "nonCritical", label: "dmg.nonCrit" }] }),
    computed: {
        visibleKeys() { return visibleDamageReactionKeys(this.analysisFromWasm) },
        element() {
            return this.analysisFromWasm.element
        },

        normalDamageTitle() {
            // if (this.analysisFromWasm.is_heal) {
            //     return "治疗"
            // } else {
            //     const map = {
            //         "Pyro": "火元素伤害",
            //         "Hydro": "水元素伤害",
            //         "Electro": "雷元素伤害",
            //         "Cryo": "冰元素伤害",
            //         "Dendro": "草元素伤害",
            //         "Geo": "岩元素伤害",
            //         "Anemo": "风元素伤害",
            //         "Physical": "物理伤害",
            //     }
            //     return map[this.element]
            // }

            if (this.analysisFromWasm.is_heal) {
                return this.t("dmg.heal")
            } else {
                return this.t("dmg", this.element)
            }
        },

        tableData() {
            return this.visibleKeys.map(key => {
                const old = sameHitBaseline(this.analysisFromWasm, this.baseline, key) == null ? null : this.baseline[key]
                return {
                    key,
                    expectation: damageComparison(this.analysisFromWasm[key].expectation, old?.expectation),
                    critical: damageComparison(this.analysisFromWasm[key].critical, old?.critical),
                    nonCritical: damageComparison(this.analysisFromWasm[key].non_critical, old?.non_critical),
                    name: key === 'normal' ? this.normalDamageTitle : damageReactionLabel(key),
                }
            })
        }
    },
    setup() {
        const { t } = useI18n()

        return {
            t, isDirectDamageReaction
        }
    }
}
</script>

<style scoped lang="scss">
.damage-feature { display: contents; font-variant-numeric: tabular-nums; }
.feature-result { container-type: inline-size; min-width: 0; overflow-wrap: anywhere; }
.feature-label, .feature-change { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 10px; color: var(--cx-dim); }
.feature-number { margin: 6px 0; font: 750 clamp(38px, 15cqi, 68px)/1.05 var(--sans); letter-spacing: -.025em; }
.feature-change { font-size: 14px; }
.feature-tag { align-self: center; height: 26px; padding: 0 10px; display: inline-flex; align-items: center; border-radius: 999px; background: var(--cx-step-2); color: var(--cx-dim); font-size: 12px; }
.direct-reaction-tag {
    box-sizing: border-box;
    border: 1px solid var(--cx-gold);
    background: var(--cx-gold);
    color: var(--cx-gold-on);
}
.feature-sub { display: flex; flex-wrap: wrap; gap: 10px 32px; margin-top: 16px; }
.feature-sub span { display: block; color: var(--cx-dim); font-size: 13px; }
.feature-sub b { font-size: clamp(20px, 6cqi, 28px); }
.damage-feature s { display: inline-block; color: var(--cx-dim); text-decoration: none; font-weight: 400; font-size: .8em; }
.feature-reactions {
    grid-column: 1 / -1;
    order: 1;
    table-layout: fixed;
    width: 100%;
    border-spacing: 0;
    background: var(--cx-step);
    border-radius: 12px;
    overflow: hidden;
    th, td { padding: 10px 16px; text-align: right; overflow-wrap: anywhere; }
    th:first-child { text-align: left; }
    thead th { color: var(--cx-dim); font-size: 13px; font-weight: 500; }
    tbody tr > * { border-top: 1px solid var(--cx-step-2); }
    td b { display: inline-block; }
    td s { margin-right: 6px; }
}
@container damage-results (max-width: 560px) {
    .feature-reactions {
        font-size: 13px;
        th, td { padding: 9px 4px; }
        thead th { font-size: 12px; }
        td s { display: block; margin: 0; }
        .feature-tag { padding: 2px 4px; height: auto; }
    }
}
@container damage-results (max-width: 360px) {
    .feature-reactions {
        display: block;
        thead, tbody { display: block; }
        tr { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); }
        thead th:first-child { display: none; }
        tbody th { grid-column: 1 / -1; padding: 8px 9px 0; }
        th:not(:first-child), td { text-align: center; }
        tbody td { border: 0; padding-top: 4px; }
    }
}
.damage-feature .increase { color: var(--cx-up); }
.damage-feature .decrease { color: var(--cx-down); }
.damage-table-wrap { overflow: auto; border: 1px solid var(--cx-step-2); border-radius: 8px; }
.damage-table-wrap:focus-visible { outline: 2px solid var(--cx-gold); outline-offset: 2px; }
.damage-table { width: 100%; border-collapse: collapse; }
.damage-table th, .damage-table td { padding: 8px 10px; border-bottom: 1px solid var(--cx-step-2); text-align: right; }
.damage-table th:first-child { text-align: left; }
.damage-table thead { background: var(--cx-step); white-space: nowrap; }
.damage-table tbody tr:last-child > * { border-bottom: 0; }
.damage-values { display: inline-flex; flex-direction: column; max-width: 100%; color: var(--cx-letter); font-variant-numeric: tabular-nums; }
.damage-values.expected { font-weight: 650; color: var(--cx-gold); }
.value-line, .change-line { display: flex; flex-wrap: wrap; gap: 0 4px; align-items: baseline; }
.damage-number { white-space: nowrap; word-break: normal; }
.before-value { color: var(--cx-letter); white-space: nowrap; }
.increase { color: var(--cx-up); }
.decrease { color: var(--cx-down); }
.item {
    height: 32px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 14px;

    &:hover {
        background-color: rgb(241, 241, 241);
    }

    .name {
        
    }

    .numbers {
        display: flex;
        gap: 4px;
    }

    .number {
        padding: 4px;
        border-radius: 3px;
    }

    .melt {
        color: rgb(63, 63, 63);
        // background-color: rgb(155, 218, 255);
        background-image: url("@image/misc/cryo");
        // background-size: 48px;
        background-position-x: -20px;
        background-position-y: -30px;
        background-repeat: no-repeat;
    }

    .pyro {
        color: rgb(255, 95, 95);
        background-color: rgb(255, 224, 224);
    }

    .physical {
        color: rgb(71, 71, 71);
        background-color: rgb(218, 218, 218);
    }
}
</style>
