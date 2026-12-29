<template>
    <div class="damage-analysis">
        <div class="damage-summary">
            <div class="damage-reaction-controls">
                <UiSegmentedControl v-model="damageType" class="damage-type-control"
                    label="伤害类型" :options="nativeResults.nativeResults ? nativeChoices : compositionOptions" />
                <span v-if="nativeRow?.event_probability != null">触发概率 {{ formatStellarDamage(nativeRow.event_probability * 100) }}%</span>
                <template v-else-if="teamHit">
                    <span v-if="eventProbability !== 1">触发概率 {{ formatStellarDamage(eventProbability * 100) }}%</span>
                    <span v-if="targetCount !== 1">目标数 {{ targetCount }}</span>
                </template>
            </div>
            <DamageMetrics v-if="selectedActualResult" :result="selectedActualResult"
                :single-label="isHeal || isShield ? normalDamageName : undefined"
                :format="selectedLunar ? formatLunarDamage : formatStellarDamage" />
        </div>

        <dl v-if="stageFields.length" class="native-detail stage-list">
            <div v-for="item in stageFields" :key="item.key">
                <dt>{{ item.label }}</dt><dd>{{ item.value }}</dd>
            </div>
        </dl>
        <lunar-damage-detail v-if="selectedLunar" :state="selectedLunar" :calculation="lunarPreview" />
        <stellar-damage-detail v-else-if="selectedStellarDetail" :state="selectedStellarDetail" :kind="damageType" />
        <template v-else-if="nativeRow">
            <div v-if="selectedOrdinary" class="ordinary-sources source-grid">
                <DamageAnalysisUtil v-for="(group, stat) in selectedOrdinary.groups" :key="damageType + stat"
                    :title="group.title" :arr="group.rows" :precision="5" />
            </div>
        </template>
        <div v-else-if="!selectedStellarResult" class="composition-sections">
            <section v-for="section in legacySections" :key="section.label" class="composition-region"
                :class="{ compact: section.columns.length <= 2 }">
                <h3>
                    {{ section.label }}
                    <span v-if="section.value != null">{{ section.value }}</span>
                </h3>
                <div class="source-grid">
                    <template v-for="column in section.columns" :key="column.title">
                        <DamageAnalysisUtil v-if="column.rows" :arr="column.rows" :title="column.title" />
                        <div v-else class="source-heading single-value">
                            <span>{{ column.title }}</span><strong>{{ column.value }}</strong>
                        </div>
                    </template>
                </div>
            </section>
        </div>
    </div>
</template>

<script>
import DamageAnalysisUtil from "./DamageAnalysisUtil"
import DamageMetrics from './DamageMetrics.vue'
import StellarDamageDetail from './StellarDamageDetail.vue'
import LunarDamageDetail from './LunarDamageDetail.vue'
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'
import {STELLAR_DETAIL_KEYS,stellarDetail,stellarDetailState,stellarCalculation} from '@/algorithms/stellar-detail.mjs'
import {lunarDetailState, lunarCalculation} from '@/algorithms/lunar-detail.mjs'
import { LEVEL_MULTIPLIER } from "@/constants/levelMultiplier"
import { damageReactionOptions, defaultDamageReaction } from "@/algorithms/reaction-labels.mjs"
import { DAMAGE_REACTION_LABELS } from '@/algorithms/reaction-labels.mjs'
import { ordinaryDetailState, ordinaryCalculation } from '@/algorithms/ordinary-detail.mjs'
import { nativeDetailRows, reactionDetailRows } from '@/native/analysis.mjs'

function sum(arr) {
    let s = 0
    for (let item of arr) {
        if (item.checked) {
            s += parseFloat(item.value)
        }
    }
    return s
}

export default {
    name: "DamageAnalysis",
    components: {
        DamageAnalysisUtil, DamageMetrics, StellarDamageDetail, LunarDamageDetail, UiSegmentedControl
    },
    props: { enemyConfig: {}, characterLevel: {}, characterName: {}, shadcn: Boolean },
    data() {
        return {
            damageType: "normal",
            teamHit: false,
            ignoreDefense: false,
            eventProbability: 1,
            targetCount: 1,
            atkAdditiveRatioState: [],
            stellarResults: [],
            reactionOptions: [],
            nativeResults: {},
            ordinaryStates: {},
            stellarDetailStates: {},
            lunarStates: {},
            independentState: [],
            finalIndependentState: [],
            element: "Pyro",
            isHeal: false,
            isShield: false,
            isDamage: true,

            atkState: [{ name: "test", value: 1000, checked: true }],
            atkRatioState: [{ name: "test", value: 1000, checked: true }],
            defState: [],
            defRatioState: [],
            hpState: [],
            hpRatioState: [],
            emState: [],
            emRatioState: [],
            extraDamageState: [],
            spreadState: [],
            aggravateState: [],
            criticalState: [],
            criticalDamageState: [],
            meltEnhanceState: [],
            vaporizeEnhanceState: [],
            defMinusState: [],
            defPenetrationState: [],
            resMinusState: [],
            bonusState: [],
            healingBonusState: []
        }
    },
    methods: {
        formatLunarDamage(value) {
            return value.toLocaleString('zh-CN', { maximumFractionDigits: 4 })
        },
        formatStellarDamage(value) {
            return Number.isFinite(value) ? value.toLocaleString('zh-CN', {maximumFractionDigits: 2}) : "—"
        },
        setValue(analysis) {
            this.teamHit = analysis.team_hit === true
            this.ignoreDefense = analysis.ignore_defense === true
            this.eventProbability = analysis.event_probability ?? 1
            this.targetCount = this.teamHit ? (analysis.target_count ?? 1) : 1
            this.nativeResults = analysis
            this.element = analysis.element
            this.isHeal = analysis.is_heal
            this.isShield = analysis.is_shield
            this.isDamage = !this.isHeal && !this.isShield
            this.ordinaryStates = {}
            if (analysis.nativeResults) {
                this.lunarStates = {}
                this.stellarDetailStates = {}
                for (const [key, row] of Object.entries(analysis.nativeResults)) {
                    if (!row.detail?.sources) continue
                    if (row.kind === 'damage' && !key.startsWith('direct_')) {
                        this.ordinaryStates[key] = ordinaryDetailState(row, key)
                    } else if (STELLAR_DETAIL_KEYS.includes(key)) {
                        this.stellarDetailStates[key] = stellarDetailState(stellarDetail(analysis, key, row.panel.recipient))
                    } else if (key.startsWith('direct_moon')) {
                        this.lunarStates[key] = lunarDetailState(analysis, key, row.panel.recipient, this.enemyConfig)
                    }
                }
                this.damageType = defaultDamageReaction(analysis) || Object.keys(analysis.nativeResults)[0]
                return
            }
            this.stellarDetailStates = Object.fromEntries(STELLAR_DETAIL_KEYS.filter(key => analysis[key]).map(key => [key, stellarDetailState(stellarDetail(analysis,key,this.characterName))]))
            let map = {
                "independentState": "independent_damage_multiplier",
                "finalIndependentState": "independent_multiplier",
                "atkState": "atk",
                "atkRatioState": "atk_ratio",
                "atkAdditiveRatioState": "atk_additive_ratio",
                "defState": "def",
                "defRatioState": "def_ratio",
                "hpState": "hp",
                "hpRatioState": "hp_ratio",
                "emState": "em",
                "emRatioState": "em_ratio",
                "extraDamageState": "extra_damage",
                "criticalState": "critical",
                "criticalDamageState": "critical_damage",
                "meltEnhanceState": "melt_enhance",
                "vaporizeEnhanceState": "vaporize_enhance",
                "bonusState": "bonus",
                "defMinusState": "def_minus",
                "defPenetrationState": "def_penetration",
                "resMinusState": "res_minus",
                "healingBonusState": "healing_bonus",
                "aggravateState": "aggravate_compose",
                "spreadState": "spread_compose",
            }
            this.reactionOptions = damageReactionOptions(analysis, { includeUncalibrated: true })
            this.stellarResults = this.reactionOptions.filter(({ key }) => !['normal', 'melt', 'vaporize', 'spread', 'aggravate'].includes(key))
                .map(option => ({ ...option, ...analysis[option.key], reason: analysis.reaction_availability?.[option.key]?.reason }))
            this.lunarStates = {}
            for (const {key} of this.reactionOptions) {
                if (key.startsWith('direct_moon') || (key === 'normal' && analysis.damage_kind === 'lunarCrystallize')) {
                    this.lunarStates[key] = lunarDetailState(analysis, key, this.characterName, this.enemyConfig)
                }
            }
            const preferred = defaultDamageReaction(analysis)
            this.damageType = preferred || this.reactionOptions[0]?.key || ''
            for (let key in map) {
                let fromKey = map[key]
                let temp = []
                for (let i in analysis[fromKey]) {
                    temp.push({
                        name: i,
                        checked: true,
                        value: analysis[fromKey][i]
                    })
                }
                this[key] = temp
            }
        }
    },
    computed: {
        nativeRow() {
            return this.nativeResults.nativeResults?.[this.damageType]
        },
        legacySections() {
            const sections = []
            const group = (title, rows) => ({ title, rows })
            const add = (label, columns, value) => {
                const populated = columns.filter(column => column.rows?.length || column.value != null)
                if (populated.length) sections.push({ label, columns: populated, value })
            }
            const base = []
            for (const [name, stat, ratio] of [
                ['攻击力', this.atkState, this.atkRatioState],
                ['防御力', this.defState, this.defRatioState],
                ['生命值', this.hpState, this.hpRatioState],
                ['元素精通', this.emState, this.emRatioState],
            ]) {
                if (ratio.length) base.push(group(name, stat), group(name + '倍率', ratio))
            }
            base.push(group('最终独立倍率增量', this.finalIndependentState),
                group('普通独立倍率增量', this.independentState),
                group('逐次攻击力加算倍率', this.atkAdditiveRatioState), group('其他', this.extraDamageState))
            const spread = this.damageType === 'spread'
            const aggravate = this.damageType === 'aggravate'
            const round = value => Math.round(value * 100) / 100
            if (spread || aggravate) {
                const label = spread ? '蔓激化' : '超激化'
                base.push({ title: label + '基础伤害', value: round(this.baseDamageQuicken) },
                    group(label + '伤害提升', spread ? this.spreadState : this.aggravateState))
            }
            add(this.baseRegionName, base, round(spread ? this.baseDamageSpread : aggravate ? this.baseDamageAggravate : this.baseDamage))
            if (this.isDamage) {
                add('暴击', [group('暴击率', this.criticalState), group('暴击伤害', this.criticalDamageState)],
                    round(this.critical * this.criticalDamage))
            }
            add('加成', [group(this.bonusRegionName, this.bonusRegionState)])
            if (this.damageType === 'melt' || this.damageType === 'vaporize') {
                const melt = this.damageType === 'melt'
                add('增幅伤害加成', [{ title: '反应倍率', value: this.reactionRatio },
                    group(melt ? '融化伤害加成' : '蒸发伤害加成', melt ? this.meltEnhanceState : this.vaporizeEnhanceState)])
            }
            if (this.isDamage) {
                add('防御乘区', [group('减防', this.defMinusState), group('穿防', this.defPenetrationState)])
                add('抗性乘区', [group('减抗', this.resMinusState)])
            }
            return sections
        },
        nativeChoices() {
            return Object.entries(this.nativeResults.nativeResults).map(([value,row]) => ({
                value, label: ['reaction','equipment'].includes(row.kind) ? row.skill
                    : value === 'normal' ? this.normalDamageName : DAMAGE_REACTION_LABELS[value],
            }))
        },
        selectedOrdinary() { return this.ordinaryStates[this.damageType] },
        nativeOrdinaryPreview() { return this.selectedOrdinary && ordinaryCalculation(this.selectedOrdinary) },
        stageFields() {
            if (this.stellarPreview) return reactionDetailRows(this.stellarPreview)
            if (this.selectedLunar) return this.selectedLunar.archivedHarmony ? [] : reactionDetailRows(this.lunarPreview)
            if (this.nativeOrdinaryPreview) return nativeDetailRows(this.nativeOrdinaryPreview)
            return this.nativeRow ? nativeDetailRows(this.nativeRow) : []
        },
        compositionOptions() {
            return this.reactionOptions.map(option => ({
                value: option.key,
                label: option.key === 'normal' ? this.normalDamageName : option.label,
            }))
        },
        selectedLunar() { return this.lunarStates[this.damageType] },
        lunarPreview() { return this.selectedLunar && lunarCalculation(this.selectedLunar) },
        selectedStellarDetail() { return this.stellarDetailStates[this.damageType] },
        stellarPreview() { return this.selectedStellarDetail && stellarCalculation(this.selectedStellarDetail, this.enemyConfig) },
        selectedActualResult() {
            if (this.nativeOrdinaryPreview) return this.nativeOrdinaryPreview.result
            if (this.selectedLunar) return this.lunarPreview.result
            if (this.teamHit) {
                const n = this.baseDamage * (1 + this.bonus) * this.defMultiplier * this.resRatio * this.eventProbability * this.targetCount
                return {non_critical: n, critical: n * (1 + this.criticalDamage), expectation: n * (1 + this.critical * this.criticalDamage)}
            }
            return this.stellarPreview ? this.stellarPreview.result : this.nativeResults[this.damageType]
        },
        ordinaryPreview() {
            return { normal: this.damageNormal, melt: this.damageMelt, vaporize: this.damageVaporize,
                spread: this.damageSpread, aggravate: this.damageAggravate }[this.damageType]
        },
        selectedStellarResult() {
            return this.stellarResults.find(result => result.key === this.damageType)
        },
        normalDamageName() {
            if (this.nativeResults.damage_kind === 'lunarCrystallize') return '月笼谐奏'
            const map = {
                "Pyro": "火元素伤害",
                "Electro": "雷元素伤害",
                "Hydro": "水元素伤害",
                "Anemo": "风元素伤害",
                "Geo": "岩元素伤害",
                "Dendro": "草元素伤害",
                "Cryo": "冰元素伤害",
                "Physical": "物理伤害"
            }
            if (this.isHeal) {
                return "治疗量"
            } else if (this.isShield) {
                return "护盾量"
            } else {
                return map[this.element]
            }
        },

        showMeltOption() {
            return (this.element === "Cryo" || this.element === "Pyro") && this.isDamage
        },

        showVaporizeOption() {
            return (this.element === "Pyro" || this.element === "Hydro") && this.isDamage
        },

        showSpreadOption() {
            return this.element === "Dendro"
        },

        showAggravateOption() {
            return this.element === "Electro"
        },

        showMoonfallOption() {
            return this.element === "Dendro" || this.element === "Hydro"
        },

        showMoonElectroOption() {
            return this.element === "Electro" || this.element === "Hydro"
        },

        showDirectMoonElectroOption() {
            return this.element === "Electro" || this.element === "Hydro"
        },
        
        baseRegionName() {
            if (this.isHeal) {
                return "基础治疗"
            } else {
                return "基础伤害"
            }
        },

        bonusRegionState() {
            if (this.isHeal) {
                return this.healingBonusState
            } else {
                return this.bonusState
            }
        },

        bonusRegionName() {
            if (this.isHeal) {
                return "治疗加成"
            } else {
                return "伤害加成"
            }
        },

        reactionRatio() {
            let map = {
                "Cryomelt": 1.5,
                "Pyromelt": 2,
                "Pyrovaporize": 1.5,
                "Hydrovaporize": 2
            }

            return map[this.element + this.damageType]
        },

        atk() {
            return sum(this.atkState)
        },

        atkRatio() {
            return sum(this.atkRatioState)
        },

        def() {
            return sum(this.defState)
        },

        defRatio() {
            return sum(this.defRatioState)
        },

        hp() {
            return sum(this.hpState)
        },

        hpRatio() {
            return sum(this.hpRatioState)
        },

        em() {
            return sum(this.emState)
        },

        emRatio() {
            return sum(this.emRatioState)
        },

        extraDamage() {
            return sum(this.extraDamageState)
        },

        bonus() {
            return sum(this.bonusState)
        },

        healingBonus() {
            return sum(this.healingBonusState)
        },

        critical() {
            return Math.max(0, Math.min(sum(this.criticalState), 1))
        },

        criticalDamage() {
            return sum(this.criticalDamageState)
        },

        meltEnhance() {
            return sum(this.meltEnhanceState)
        },

        vaporizeEnhance() {
            return sum(this.vaporizeEnhanceState)
        },

        defMinus() {
            return sum(this.defMinusState)
        },

        defPenetration() {
            return sum(this.defPenetrationState)
        },

        resMinus() {
            return sum(this.resMinusState)
        },

        baseDamage() {
            return (this.atk * this.atkRatio + this.def * this.defRatio + this.hp * this.hpRatio + this.em * this.emRatio) * (1 + sum(this.independentState)) + this.atk * sum(this.atkAdditiveRatioState) + this.extraDamage;
        },

        spreadEnhance() {
            return sum(this.spreadState)
        },

        aggravateEnhance() {
            console.log(this.aggravateState)
            return sum(this.aggravateState)
        },






        baseDamageSpread() {
            return this.baseDamage + LEVEL_MULTIPLIER[this.characterLevel - 1] * 1.25 * (1 + this.spreadEnhance)
        },

        baseDamageAggravate() {
            return this.baseDamage + LEVEL_MULTIPLIER[this.characterLevel - 1] * 1.15 * (1 + this.aggravateEnhance)
        },




        baseDamageQuicken() {
            return LEVEL_MULTIPLIER[this.characterLevel - 1] * (this.damageType === "spread" ? 1.25 : 1.15)
        },


        // 元素精通对反应伤害的加成

        resRatio() {
            // default res to 0.1
            // console.log(this.enemyConfig)
            const originalRes = this.enemyConfig[this.element.toLowerCase() + "_res"]
            const res = originalRes - this.resMinus
            if (this.teamHit) return res < 0 ? 1 - res / 2 : res < .75 ? 1 - res : 1 / (1 + res * 4)
            let res_ratio
            if (res > 0.75) {
                res_ratio = 1 / (1 + res * 4)
            } else if (res > 0) {
                res_ratio = 1 - res
            } else {
                res_ratio = 1 - res / 2
            }
            return res_ratio
        },

        defMultiplier() {
            if (this.teamHit && this.ignoreDefense) return 1
            const enemyLevel = this.enemyConfig.level
            const characterLevel = this.characterLevel
            const c = 100 + characterLevel
            if (this.teamHit) return c / ((1 - Math.min(1, this.defPenetration)) * (1 - Math.min(.9, this.defMinus)) * (100 + enemyLevel) + c)
            return c / ((1 - this.defPenetration) * (1 - this.defMinus) * (100 + enemyLevel) + c)
        },

        damageSpread() {
            return (1 + sum(this.finalIndependentState)) * this.baseDamageSpread * (1 + this.critical * this.criticalDamage) * (1 + this.bonus) * this.resRatio * this.defMultiplier
        },

        damageAggravate() {
            return (1 + sum(this.finalIndependentState)) * this.baseDamageAggravate * (1 + this.critical * this.criticalDamage) * (1 + this.bonus) * this.resRatio * this.defMultiplier
        },




        damageNormal() {
            let d
            if (this.isHeal) {
                d = this.baseDamage * (1 + this.healingBonus)
            } else {
                d = (1 + sum(this.finalIndependentState)) * this.baseDamage * (1 + this.critical * this.criticalDamage) * (1 + this.bonus) * this.resRatio * this.defMultiplier
            }
            return d * (this.teamHit ? this.eventProbability * this.targetCount : 1)
        },

        damageMelt() {
            const d = this.damageNormal * this.reactionRatio * (1 + this.meltEnhance)
            return d
        },

        damageVaporize() {
            const d = this.damageNormal * this.reactionRatio * (1 + this.vaporizeEnhance)
            return d
        }
    }
}
</script>
<style scoped>
.damage-analysis {
    container: damage / inline-size;
    min-width: 0;
    color: var(--cx-letter);
    font-size: 14px;
    line-height: 1.45;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
}
.damage-summary { display: grid; gap: 10px; padding-bottom: 14px; background: var(--cx-card); }
.damage-reaction-controls { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 14px; color: var(--cx-dim); font-size: 13px; }
.damage-type-control.ui-segmented {
    max-width: 100%;
    gap: 6px;
    padding: 0;
    border: 0;
    background: transparent;
}
.damage-type-control :deep(.ui-segment) {
    min-height: 34px;
    padding: 6px 16px;
    border-radius: 999px;
    background: var(--cx-ground);
    overflow-wrap: anywhere;
    text-wrap: balance;
}
.damage-type-control :deep(.ui-segment[data-state="unchecked"]:enabled:hover) {
    color: var(--cx-gold);
    background: var(--cx-picked);
}
.damage-type-control :deep(.ui-segment[data-state="checked"]) {
    color: var(--cx-gold-on);
    background: var(--cx-gold);
}
.damage-type-control :deep(.ui-segment[data-state="checked"]:only-child) {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding-inline: 12px 14px;
    color: var(--cx-gold);
    background: var(--cx-picked);
    cursor: default;
}
.damage-type-control :deep(.ui-segment:only-child)::before {
    content: "";
    flex: none;
    width: 12px;
    height: 12px;
    background: currentColor;
    clip-path: polygon(50% 0, 65% 35%, 100% 50%, 65% 65%, 50% 100%, 35% 65%, 0 50%, 35% 35%);
}
.damage-analysis :deep(.stage-list) {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(126px, 100%), 1fr));
    gap: 10px 14px;
    padding: 12px 14px;
    margin: 0 0 14px;
    border-radius: 10px;
    background: var(--cx-step);
}
.damage-analysis :deep(.stage-list dt) { font-size: 12px; color: var(--cx-dim); }
.damage-analysis :deep(.stage-list dd) { margin: 3px 0 0; font-weight: 600; }
.damage-analysis :deep(.composition-sections) {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(520px, 100%), 1fr));
    gap: 18px 14px;
    align-items: start;
}
.damage-analysis :deep(.composition-region:not(.compact)) { grid-column: 1 / -1; }
.damage-analysis :deep(.composition-region h3) {
    display: flex;
    align-items: baseline;
    gap: 10px;
    margin: 0 0 9px;
    font-size: 15px;
    line-height: 1.3;
    padding-left: 9px;
    border-left: 3px solid var(--cx-gold);
}
.damage-analysis :deep(.composition-region h3 span) { font-size: 13px; color: var(--cx-dim); }
.damage-analysis :deep(.source-grid) {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(268px, 100%), 1fr));
    gap: 10px;
    align-items: start;
}
.damage-analysis :deep(.themed-composition),
.damage-analysis :deep(.single-value) {
    min-width: 0;
    border-radius: 10px;
    border: 1px solid var(--cx-step-2);
    background: var(--cx-card);
}
.damage-analysis :deep(.source-heading) {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 11px;
    border-radius: 9px 9px 0 0;
    background: var(--cx-step);
    font-weight: 600;
    font-size: 13px;
    text-wrap: balance;
}
.damage-analysis :deep(.source-heading strong) { color: var(--cx-gold); }
.damage-analysis :deep(.source-heading.single-value) { border-radius: 10px; }
@container damage (min-width: 640px) {
    .damage-analysis :deep(.source-grid:has(> :nth-child(4)) > .many-sources) { grid-row: span 2; }
    .damage-analysis :deep(.source-grid:has(> :nth-child(6)) > .many-sources:has(> :nth-child(9))) { grid-row: span 3; }
}
@container damage (max-width: 639px) {
    .damage-analysis :deep(.source-grid) { grid-template-columns: minmax(0, 1fr); }
    .damage-type-control :deep(.ui-segment) { min-height: 36px; }
}
@media (min-height: 560px) {
    @container damage (min-width: 780px) {
        .damage-summary { position: sticky; top: -4px; z-index: 2; padding-top: 4px; }
        .damage-analysis :deep(.item) { scroll-margin-top: 150px; }
    }
}
</style>
