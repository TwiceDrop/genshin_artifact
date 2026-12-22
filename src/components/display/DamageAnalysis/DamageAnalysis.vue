<template>
    <template v-if="nativeResults.nativeResults">
        <UiSegmentedControl v-model="damageType" class="damage-type-control"
            label="伤害类型" :options="nativeChoices" />
        <lunar-damage-detail v-if="selectedLunar" :state="selectedLunar" :calculation="lunarPreview" />
        <template v-else-if="selectedStellarDetail">
            <DamageMetrics :result="selectedActualResult" :format="formatStellarDamage" />
            <stellar-damage-detail :state="selectedStellarDetail" :kind="damageType" />
        </template>
        <template v-else-if="nativeResults.nativeResults[damageType]">
            <span v-if="nativeResults.nativeResults[damageType].event_probability != null">
                触发概率 {{ formatStellarDamage(nativeResults.nativeResults[damageType].event_probability * 100) }}%
            </span>
            <span v-if="isHeal || isShield" class="damage-display">{{ formatStellarDamage(nativeResults[damageType].expectation) }}</span>
            <DamageMetrics v-else :result="selectedActualResult" :format="formatStellarDamage" />
            <dl class="native-detail">
                <div v-for="item in nativeFields" :key="item.key">
                    <dt>{{ item.label }}</dt><dd>{{ item.value }}</dd>
                </div>
            </dl>
            <div v-if="selectedOrdinary" class="ordinary-sources">
                <DamageAnalysisUtil v-for="(group, stat) in selectedOrdinary.groups" :key="damageType + stat"
                    :title="group.title" :arr="group.rows" :precision="5" />
            </div>
        </template>
    </template>
    <template v-else>
    <div style="margin-bottom: 16px;" class="flex-row damage-reaction-controls">
        <UiSegmentedControl v-model="damageType" class="damage-type-control"
            label="伤害类型" :options="compositionOptions" />

        <template v-if="teamHit && selectedActualResult">
            <span v-if="eventProbability !== 1">触发概率 {{ formatStellarDamage(eventProbability * 100) }}%</span>
            <span v-if="targetCount !== 1">目标数 {{ targetCount }}</span>
            <span>期望伤害 {{ formatStellarDamage(selectedActualResult.expectation) }}</span>
            <span>暴击伤害 {{ formatStellarDamage(selectedActualResult.critical) }}</span>
            <span>非暴击伤害 {{ formatStellarDamage(selectedActualResult.non_critical) }}</span>
</template>
        <span class="damage-display" v-else-if="selectedActualResult">{{ formatStellarDamage(selectedActualResult.expectation) }}</span>
    </div>

    <lunar-damage-detail v-if="selectedLunar" :state="selectedLunar" :calculation="lunarPreview" />
    <stellar-damage-detail v-else-if="selectedStellarDetail" :state="selectedStellarDetail" :kind="damageType" />
    <section v-else-if="selectedStellarResult" class="stellar-detail">
        <DamageMetrics :result="selectedStellarResult" :format="formatStellarDamage" />
    </section>

    <div v-if="!selectedStellarResult && !selectedLunar" class="header-row composition-scroll"
        :tabindex="0" :aria-label="baseRegionName" style="overflow: auto; margin-bottom: 16px;">
        <div>
            <div class="big-title base-damage-region" :title="Math.round(baseDamageSpread*100)/100" v-if="damageType === 'spread'">{{ baseRegionName }}</div>
            <div class="big-title base-damage-region" :title="Math.round(baseDamageAggravate*100)/100" v-else-if="damageType === 'aggravate'">{{ baseRegionName }}</div>
            <div class="big-title base-damage-region" :title="Math.round(baseDamage*100)/100" v-else>{{ baseRegionName }}</div>
            <div class="header-row">
                <damage-analysis-util
                    v-if="atkRatioState.length > 0"
                    :arr="atkState"
                    title="攻击力"
                ></damage-analysis-util>
                <damage-analysis-util
                    v-if="atkRatioState.length > 0"
                    :arr="atkRatioState"
                    title="攻击力倍率"
                ></damage-analysis-util>
                <damage-analysis-util
                    v-if="defRatioState.length > 0"
                    :arr="defState"
                    title="防御力"
                ></damage-analysis-util>
                <damage-analysis-util
                    v-if="defRatioState.length > 0"
                    :arr="defRatioState"
                    title="防御力倍率"
                ></damage-analysis-util>
                <damage-analysis-util
                    v-if="hpRatioState.length > 0"
                    :arr="hpState"
                    title="生命值"
                ></damage-analysis-util>
                <damage-analysis-util
                    v-if="hpRatioState.length > 0"
                    :arr="hpRatioState"
                    title="生命值倍率"
                ></damage-analysis-util>
                <damage-analysis-util
                    v-if="emRatioState.length > 0"
                    :arr="emState"
                    title="元素精通"
                ></damage-analysis-util>
                <damage-analysis-util
                    v-if="emRatioState.length > 0"
                    :arr="emRatioState"
                    title="元素精通倍率"
                ></damage-analysis-util>
                <damage-analysis-util v-if="finalIndependentState.length" :arr="finalIndependentState" title="最终独立倍率增量"></damage-analysis-util>
                <damage-analysis-util v-if="independentState.length" :arr="independentState" title="普通独立倍率增量"></damage-analysis-util>
                <damage-analysis-util v-if="atkAdditiveRatioState.length" :arr="atkAdditiveRatioState" title="逐次攻击力加算倍率"></damage-analysis-util>
                <damage-analysis-util
                    v-if="extraDamageState.length > 0"
                    :arr="extraDamageState"
                    title="其他"
                ></damage-analysis-util>
                <div v-if="damageType === 'spread'" style="min-width: 100px">
                    <div class="big-title" style="background: var(--cx-step)">蔓激化基础伤害</div>
                    <div class="header-row" style="height: 100%; display: flex; align-items: center; justify-content: center">
                        <span>{{ Math.round(baseDamageQuicken * 100) / 100 }}</span>
                    </div>
                </div>
                <div v-if="damageType === 'aggravate'" style="min-width: 100px">
                    <div class="big-title" style="background: var(--cx-step)">超激化基础伤害</div>
                    <div class="header-row" style="height: 100%; display: flex; align-items: center; justify-content: center">
                        <span>{{ Math.round(baseDamageQuicken * 100) / 100 }}</span>
                    </div>
                </div>
                <damage-analysis-util
                    v-if="damageType === 'spread'"
                    :arr="spreadState"
                    title="蔓激化伤害提升"
                ></damage-analysis-util>
                <damage-analysis-util
                    v-if="damageType === 'aggravate'"
                    :arr="aggravateState"
                    title="超激化伤害提升"
                ></damage-analysis-util>
            </div>
        </div>
        <div v-show="isDamage">
            <div class="big-title critical-region" :title="Math.round(this.critical * this.criticalDamage * 100)/100">暴击</div>
            <div class="header-row">
                <damage-analysis-util
                    :arr="criticalState"
                    title="暴击率"
                ></damage-analysis-util>
                <damage-analysis-util
                    :arr="criticalDamageState"
                    title="暴击伤害"
                ></damage-analysis-util>
            </div>
        </div>
        <div>
            <div class="big-title bonus-region">加成</div>
            <div class="header-row">
                <damage-analysis-util
                    :arr="bonusRegionState"
                    :title="bonusRegionName"
                ></damage-analysis-util>
            </div>
        </div>
        <div v-if="damageType === 'melt' || damageType === 'vaporize'">
            <div class="big-title reaction-ratio-region">反应倍率</div>
            <div class="header-row" style="height: 100%; display: flex; align-items: center; justify-content: center">
                <span>{{ reactionRatio }}</span>
            </div>
        </div>
        <div v-if="damageType === 'melt'">
            <div class="big-title melt-region">增幅伤害加成</div>
            <div class="header-row">
                <damage-analysis-util
                    :arr="meltEnhanceState"
                    title="融化伤害加成"
                ></damage-analysis-util>
            </div>
        </div>
        <div v-if="damageType === 'vaporize'">
            <div class="big-title vaporize-region">增幅伤害加成</div>
            <div class="header-row">
                <damage-analysis-util
                    :arr="vaporizeEnhanceState"
                    title="蒸发伤害加成"
                ></damage-analysis-util>
            </div>
        </div>
    </div>

    <div v-if="isDamage && !selectedStellarResult && !selectedLunar" class="header-row composition-scroll"
        :tabindex="0" :aria-label="'防御乘区 · 抗性乘区'" style="overflow: auto">
        <div>
            <div class="big-title def-minus">防御乘区</div>
            <div class="header-row">
                <damage-analysis-util
                    :arr="defMinusState"
                    title="减防"
                ></damage-analysis-util>
                <damage-analysis-util
                    :arr="defPenetrationState"
                    title="穿防"
                ></damage-analysis-util>
            </div>
        </div>

        <div>
            <div class="big-title res-minus">抗性乘区</div>
            <div class="header-row">
                <damage-analysis-util
                    :arr="resMinusState"
                    title="减抗"
                ></damage-analysis-util>
            </div>
        </div>
    </div>
    </template>
</template>

<script>
import DamageAnalysisUtil from "./DamageAnalysisUtil"
import DamageMetrics from './DamageMetrics.vue'
import StellarDamageDetail from './StellarDamageDetail.vue'
import LunarDamageDetail from './LunarDamageDetail.vue'
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'
import {STELLAR_DETAIL_KEYS,stellarDetail,stellarDetailState,stellarDetailResult} from '@/algorithms/stellar-detail.mjs'
import {lunarDetailState, lunarCalculation} from '@/algorithms/lunar-detail.mjs'
import { LEVEL_MULTIPLIER } from "@/constants/levelMultiplier"
import { damageReactionOptions, defaultDamageReaction } from "@/algorithms/reaction-labels.mjs"
import { DAMAGE_REACTION_LABELS } from '@/algorithms/reaction-labels.mjs'
import { ordinaryDetailState, ordinaryCalculation } from '@/algorithms/ordinary-detail.mjs'
import { nativeDetailRows } from '@/native/analysis.mjs'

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
        nativeChoices() {
            return Object.entries(this.nativeResults.nativeResults).map(([value,row]) => ({
                value, label: ['reaction','equipment'].includes(row.kind) ? row.skill
                    : value === 'normal' ? this.normalDamageName : DAMAGE_REACTION_LABELS[value],
            }))
        },
        selectedOrdinary() { return this.ordinaryStates[this.damageType] },
        nativeOrdinaryPreview() { return this.selectedOrdinary && ordinaryCalculation(this.selectedOrdinary) },
        nativeFields() {
            if (this.nativeOrdinaryPreview) return nativeDetailRows(this.nativeOrdinaryPreview)
            return nativeDetailRows(this.nativeResults.nativeResults[this.damageType])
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
        selectedActualResult() {
            if (this.nativeOrdinaryPreview) return this.nativeOrdinaryPreview.result
            if (this.selectedLunar) return this.lunarPreview.result
            if (this.teamHit) {
                const n = this.baseDamage * (1 + this.bonus) * this.defMultiplier * this.resRatio * this.eventProbability * this.targetCount
                return {non_critical: n, critical: n * (1 + this.criticalDamage), expectation: n * (1 + this.critical * this.criticalDamage)}
            }
            return this.selectedStellarDetail ? stellarDetailResult(this.selectedStellarDetail,this.enemyConfig) : this.nativeResults[this.damageType]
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
.ordinary-sources { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(140px, 100%), 1fr)); gap: 12px 4px; }
.ordinary-sources > .themed-composition { width: 100%; min-width: 0; }
.native-detail { display: grid; gap: 12px; grid-template-columns: repeat(auto-fit,minmax(132px,1fr)); font-size: 13px; }
.native-detail dt { color: var(--cx-dim); }
.native-detail dd { margin: 4px 0 0; font-weight: 600; font-variant-numeric: tabular-nums; }
</style>

<style scoped lang="scss">
.damage-reaction-controls { flex-wrap: wrap; gap: 12px; }
.damage-type-control { max-width: 100%; }
.composition-scroll { border: 1px solid var(--cx-step-2); border-radius: 10px; }
.composition-scroll > div { flex: none; }
.composition-scroll:focus-visible { outline: 2px solid var(--cx-gold); outline-offset: 2px; }
.stellar-detail { overflow-x: auto; }
.stellar-detail p { color: #7a8797; font-size: 12px; line-height: 1.7; }

.header-row {
    display: flex;
    // align-items: center;
}

.big-title {
    height: 32px;
    display: flex;
    justify-content: center;
    align-items: center;
    min-width: 100px;

    &.base-damage-region {
        background-color: var(--cx-step);
    }

    &.critical-region {
        background-color: var(--cx-step-2);
    }

    &.bonus-region {
        background-color: var(--cx-step);
    }

    &.reaction-ratio-region {
        background-color: var(--cx-step-2);
    }

    &.vaporize-region {
        background-color: var(--cx-step);
    }

    &.melt-region {
        background-color: var(--cx-step);
    }

    &.def-minus {
        background-color: var(--cx-step);
    }

    &.res-minus {
        background-color: var(--cx-step-2);
    }
}
</style>
