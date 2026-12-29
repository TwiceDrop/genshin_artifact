<template>
    <div class="composition-sections">
        <section v-for="section in sections" :key="section.label" class="composition-region"
            :class="{ compact: section.columns.length <= 2 }">
            <h3>{{ section.label }}</h3>
            <div class="source-grid">
                <DamageAnalysisUtil v-for="column in section.columns" :key="column.key"
                    :arr="column.rows" :title="column.title" />
            </div>
        </section>
    </div>
</template>

<script setup>
import { computed } from 'vue'
import DamageAnalysisUtil from './DamageAnalysisUtil.vue'

const props = defineProps({ state: Object, kind: String })
const sections = computed(() => {
    const family = props.kind === 'direct_stellarconduct' ? '星超导' : '星扩散'
    const title = '直伤' + family
    const layout = [
        ['基础伤害', [
            ['scaling', props.state.scaling_name], ['ratio', title + '倍率'],
            ['mastery', '元素精通'], ['em_ratio', '元素精通倍率'],
            ['atk_addend', '基础伤害加值·攻击力倍率'], ['skill_multiplier', '技能独立倍率增量'],
            ['extra_base', '基础伤害加值'], ['independent', title + '独立倍率增量'],
            ['base_multiplier', title + '基础倍率'], ['bonus', family + '增伤'],
            ['base_bonus', family + '基础提升'], ['flat', title + '固定伤害'],
        ]],
        ['暴击', [
            ['critical', '暴击率'], ['critical_damage', '暴击伤害'],
            ['reaction_critical', family + '专属暴击率'], ['reaction_critical_damage', family + '专属暴击伤害'],
        ]],
        ['抗性乘区', [['resistance', '敌人基础抗性'], ['res_minus', '减抗']]],
        ['擢升乘区', [['elevation', family + '擢升'], ['universal_elevation', '星烁反应伤害擢升']]],
        ['独立乘区', [['final_multiplier', props.state.native ? '最终伤害倍率增量' : '星烁反应伤害提升']]],
    ]
    return layout.map(([label, groups]) => ({
        label,
        columns: groups.filter(([key]) => props.state[key]?.length && !(key === 'mastery' && props.state.scalesWithMastery))
            .map(([key, title]) => ({ key, title, rows: props.state[key] })),
    })).filter(section => section.columns.length)
})
</script>
