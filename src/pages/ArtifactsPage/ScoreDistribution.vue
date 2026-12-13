<script setup>
import { computed } from 'vue'
import { percent } from './score-percent'
const props = defineProps({ result: Object })
const bins = computed(() => {
    const { min, max, distribution } = props.result
    // Use a bounded number of nonempty bins, even for large custom weights.
    const width = Math.max(1, Math.ceil((max - min) / 40)) * 5
    const groups = new Map()
    for (const { score, probability } of distribution) {
        const start = Math.floor(score / width) * width
        groups.set(start, (groups.get(start) ?? 0) + probability)
    }
    return Array.from(groups, ([start, probability]) => ({ start, end: (start + width - .1).toFixed(1), probability }))
})
</script>
<template>
    <section>
        <h3>满级评分分布</h3>
        <div v-for="bin in bins" :key="bin.start" class="bar">
            <span>{{ bin.start }}–{{ bin.end }}</span>
            <div><i :style="{width: bin.probability * 100 + '%'}" /></div>
            <b>{{ percent(bin.probability) }}</b>
        </div>
    </section>
</template>
<style scoped>
h3 { font-size:14px; margin:0 0 10px; }
.bar { display: grid; grid-template-columns: 72px 1fr 64px; gap: 6px; align-items: center; min-height: 25px; }
.bar div, .bar i { height: 8px; border-radius: 5px; background: var(--cx-step-2); }
.bar i { display: block; background: var(--cx-teal); }
.bar b { text-align: right; }
</style>
