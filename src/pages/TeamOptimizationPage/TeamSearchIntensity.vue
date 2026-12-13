<script setup lang="ts">
import { computed } from 'vue'
import { SliderRoot, SliderTrack, SliderThumb } from 'radix-vue'

const props = defineProps<{ modelValue: number; levels: readonly { label: string; time: string }[]; disabled: boolean }>()
const emit = defineEmits<{ (event: 'update:modelValue', value: number): void }>()
const selected = computed(() => props.levels[props.modelValue])
</script>

<template>
    <div class="search-intensity">
        <div class="intensity-heading">
            <span>联合评估强度</span>
            <span><strong>{{ selected.label }}</strong> · {{ selected.time }}</span>
        </div>
        <SliderRoot class="intensity-slider" :model-value="[modelValue]" :max="levels.length - 1" :disabled="disabled"
            :style="{ '--intensity-position': modelValue / (levels.length - 1) }" @update:model-value="emit('update:modelValue', $event[0])">
            <SliderTrack class="intensity-track">
                <span class="intensity-fill" aria-hidden="true" />
                <span class="intensity-ticks" aria-hidden="true">
                    <i v-for="(level, index) in levels" :key="level.label" :class="{ filled: index <= modelValue }" />
                </span>
            </SliderTrack>
            <SliderThumb class="intensity-thumb" aria-label="联合评估强度" :aria-valuetext="`${selected.label}，${selected.time}`" />
        </SliderRoot>
        <div class="intensity-labels">
            <button v-for="(level, index) in levels" :key="level.label" type="button" tabindex="-1" :disabled="disabled"
                :aria-pressed="index === modelValue" @click="emit('update:modelValue', index)">{{ level.label }}</button>
        </div>
    </div>
</template>

<style scoped>
.search-intensity { --thumb-size: 30px; --thumb-radius: calc(var(--thumb-size) / 2); min-width: 0; }
.intensity-heading { display: flex; justify-content: space-between; gap: 8px; margin-bottom: 6px; color: var(--cx-dim); font-size: 16px; font-variant-numeric: tabular-nums; }
.intensity-heading strong, .intensity-labels button[aria-pressed="true"] { color: var(--cx-gold); font-weight: 700; }
.search-intensity :deep(.intensity-slider) { position: relative; display: flex; align-items: center; width: 100%; height: 32px; touch-action: none; }
.search-intensity :deep(.intensity-slider[data-disabled]) { opacity: .56; }
.intensity-track { position: relative; width: 100%; height: 28px; overflow: hidden; border-radius: 999px; background: var(--cx-step); box-shadow: inset 0 0 0 1px var(--cx-step-2); }
.intensity-fill { position: absolute; inset: 0 auto 0 0; width: calc(var(--thumb-radius) + var(--intensity-position) * (100% - var(--thumb-size))); background: var(--cx-gold); }
.intensity-ticks { position: absolute; inset: 0 var(--thumb-radius); display: flex; justify-content: space-between; align-items: center; pointer-events: none; }
.intensity-ticks i { width: 4px; height: 4px; margin-inline: -2px; border-radius: 50%; background: var(--cx-dim); opacity: .54; }
.intensity-ticks i.filled { background: var(--cx-gold-on); }
.intensity-thumb { display: block; box-sizing: border-box; width: var(--thumb-size); height: var(--thumb-size); border: 1px solid var(--cx-step-2); border-radius: 50%; background: #fff; box-shadow: 0 1px 4px #0003; cursor: grab; }
.intensity-thumb[data-disabled] { cursor: default; }
.intensity-thumb:focus-visible { outline: 2px solid var(--cx-gold); outline-offset: 2px; }
.intensity-labels { position: relative; display: flex; justify-content: space-between; margin-inline: var(--thumb-radius); }
.intensity-labels button { width: 40px; margin-inline: -20px; min-height: 28px; padding: 0; border: 0; border-radius: 5px; background: transparent; color: var(--cx-dim); font: inherit; font-size: 12px; white-space: nowrap; cursor: pointer; }
.intensity-labels button:hover:enabled { background: var(--cx-step); color: var(--cx-letter); }
.intensity-labels button:disabled { cursor: default; }
.intensity-labels button:first-child, .intensity-labels button:last-child { margin-inline: -15px; width: 30px; }
html[data-color-mode="dark"] .intensity-thumb { background: #f8f6f0; }
@media (prefers-reduced-motion: no-preference) { .intensity-fill { transition: width 120ms ease-out; } }
@media (max-width: 640px) { .intensity-labels button { min-height: 36px; } }
</style>
