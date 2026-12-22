<script setup>
defineProps({ result: Object, format: Function, singleLabel: String })
const metrics = [
    ['expectation', '期望伤害'],
    ['critical', '暴击伤害'],
    ['non_critical', '非暴击伤害'],
]
</script>

<template>
    <dl class="damage-metrics" :class="{ single: singleLabel }">
        <div v-for="[metric, label] in (singleLabel ? [['expectation', singleLabel]] : metrics)" :key="metric">
            <dt>{{ label }}</dt>
            <dd>{{ format(result[metric]) }}</dd>
        </div>
    </dl>
</template>

<style scoped>
.damage-metrics {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    margin: 0;
    font-variant-numeric: tabular-nums;
}
.damage-metrics.single { grid-template-columns: 1fr; }
.damage-metrics > div {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 4px 10px;
    padding: 12px 16px;
    border-radius: 10px;
    background: var(--cx-step);
}
.damage-metrics > div:first-child { background: var(--cx-picked); color: var(--cx-gold); }
dt { font-size: 13px; color: var(--cx-dim); }
div:first-child dt { color: inherit; font-weight: 600; }
dd { margin: 0; font-size: 20px; font-weight: 700; overflow-wrap: anywhere; }
@container damage (max-width: 780px) {
    .damage-metrics { gap: 6px; }
    .damage-metrics > div { flex-direction: column; padding: 9px; gap: 3px; }
    dd { font-size: 16px; }
}
@container damage (max-width: 440px) {
    .damage-metrics:not(.single) { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .damage-metrics > div:first-child { grid-column: 1 / -1; flex-direction: row; }
    .damage-metrics > div:first-child dd { font-size: 18px; }
}
</style>
