<script setup lang="ts">
import { computed } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiAlert from '@/components/ui/UiAlert.vue'
import Thumbtack from '~icons/fa6-solid/thumbtack'
import { displayScore, percentChange } from '@/algorithms/single-result-comparison.mjs'

const props = defineProps<{
    result: { current: number | null, before: number | null, pending: boolean, error: string, rollCount: number }
}>()
const emit = defineEmits(['calculate', 'pin'])
const change = computed(() => percentChange(props.result.current, props.result.before))
</script>

<template>
    <div class="dsl-damage">
        <UiButton size="small" variant="primary" :loading="result.pending" @click="emit('calculate')">
            计算 DSL 伤害
        </UiButton>
        <UiAlert v-if="result.error" tone="error">{{ result.error }}</UiAlert>
        <template v-else-if="result.current != null">
            <output>
                <span v-if="result.rollCount">简化模式期望（{{ result.rollCount }} 档平均）</span>
                <span v-if="result.before != null">{{ displayScore(result.before) }} → </span>
                <strong>{{ displayScore(result.current) }}</strong>
                <b v-if="change && result.before != null" :class="{ up: result.current > result.before, down: result.current < result.before }">{{ change }}</b>
            </output>
            <UiButton size="small" :aria-pressed="result.before != null" @click="emit('pin')">
                <Thumbtack aria-hidden="true" />{{ result.before != null ? '取消固定' : '固定' }}
            </UiButton>
        </template>
    </div>
</template>

<style scoped>
.dsl-damage { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 10px; min-width: 0; overflow-wrap: anywhere; }
output { color: var(--cx-dim); font-size: 13px; font-variant-numeric: tabular-nums; }
strong { font-size: 18px; color: var(--cx-letter); }
b { margin-left: 6px; }
.up { color: var(--cx-up); }
.down { color: var(--cx-down); }
</style>
