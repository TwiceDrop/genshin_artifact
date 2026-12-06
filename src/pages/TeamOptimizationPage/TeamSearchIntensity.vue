<script setup lang="ts">
import { computed } from 'vue'
import { SliderRoot, SliderTrack, SliderThumb } from 'radix-vue'

const props = defineProps<{ modelValue: number; levels: readonly { label: string; time: string }[]; disabled: boolean }>()
const emit = defineEmits<{ (event: 'update:modelValue', value: number): void }>()
const selected = computed(() => props.levels[props.modelValue])
</script>

<template>
    <div class="search-intensity">
        <span class="intensity-label">联合评估强度</span>
        <div class="intensity-control">
            <div class="intensity-selection">
                <strong>{{ selected.label }}</strong>
                <span>{{ selected.time }}</span>
            </div>
            <SliderRoot class="intensity-slider" :class="{ 'intensity-disabled': disabled }" :model-value="[modelValue]" :max="levels.length - 1" :disabled="disabled"
                :style="{ '--intensity-position': modelValue / (levels.length - 1) }" @update:model-value="emit('update:modelValue', $event[0])">
                <SliderTrack class="intensity-track">
                    <span class="intensity-fill" aria-hidden="true" />
                    <span class="intensity-ticks" aria-hidden="true">
                        <i v-for="(level, index) in levels" :key="level.label" :class="{ filled: index <= modelValue }" />
                    </span>
                </SliderTrack>
                <SliderThumb class="intensity-thumb" aria-label="联合评估强度" :aria-valuetext="`${selected.label}，${selected.time}`" />
            </SliderRoot>
        </div>
    </div>
</template>

<style scoped>
.search-intensity { --thumb-size: 28px; --thumb-radius: calc(var(--thumb-size) / 2); --thumb-face: #fffaf2; width: min(100%, 252px); }
.intensity-label { display: block; margin-bottom: 7px; color: var(--cx-dim); font-size: 16px; }
.intensity-control { padding: 8px 10px 6px; border: 1px solid var(--cx-step-2); border-radius: 13px; background: var(--cx-step); }
.intensity-selection { display: grid; gap: 2px; justify-items: center; margin-bottom: 5px; color: var(--cx-dim); font-size: 12px; line-height: 1.25; font-variant-numeric: tabular-nums; }
.intensity-selection strong { color: var(--cx-gold); font-size: 14px; }
.intensity-control :deep(.intensity-slider) { position: relative; display: flex; align-items: center; width: 100%; height: 35px; touch-action: none; }
.intensity-control :deep(.intensity-slider.intensity-disabled) { opacity: .56; }
.intensity-control :deep(.intensity-track) { position: relative; display: block; flex: 1; height: 24px; overflow: hidden; border-radius: 999px; background: var(--cx-card); box-shadow: inset 0 0 0 1px var(--cx-step-2); }
.intensity-fill { position: absolute; inset: 0 auto 0 0; width: calc(var(--thumb-radius) + var(--intensity-position) * (100% - var(--thumb-size))); background: var(--cx-gold); pointer-events: none; }
.intensity-ticks { position: absolute; inset: 0 var(--thumb-radius); display: flex; justify-content: space-between; align-items: center; pointer-events: none; }
.intensity-ticks i { width: 4px; height: 4px; margin-inline: -2px; border-radius: 50%; background: var(--cx-dim); opacity: .58; }
.intensity-ticks i.filled { background: var(--cx-gold-on); }
.intensity-control :deep(.intensity-thumb) { display: block; box-sizing: border-box; width: var(--thumb-size); height: var(--thumb-size); border: 1px solid #0002; border-radius: 50%; background: var(--thumb-face); box-shadow: 0 1px 4px #0003; cursor: grab; }
.intensity-control :deep(.intensity-disabled .intensity-thumb) { cursor: default; }
.intensity-control :deep(.intensity-thumb:focus-visible) { outline: 2px solid var(--cx-gold); outline-offset: 2px; }
@media (prefers-reduced-motion: no-preference) { .intensity-fill { transition: width 120ms ease-out; } }
</style>
