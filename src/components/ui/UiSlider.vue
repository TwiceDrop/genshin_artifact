<script setup lang="ts">
import { ref } from 'vue'
import { SliderRoot, SliderTrack, SliderRange, SliderThumb } from 'radix-vue'

defineProps<{ modelValue: number; label: string; min: number; max: number; step?: number; disabled?: boolean }>()
const emit = defineEmits<{ (event: 'update:modelValue', value: number): void }>()
const dragging = ref(false)
</script>

<template>
    <div class="ui-slider-field">
        <SliderRoot class="ui-slider" :class="{ 'is-dragging': dragging, 'is-disabled': disabled }"
            :model-value="[modelValue]" :min="min" :max="max" :step="step" :disabled="disabled"
            @update:model-value="emit('update:modelValue', $event[0])"
            @pointerdown="dragging = !disabled" @pointerup="dragging = false"
            @pointercancel="dragging = false" @lostpointercapture="dragging = false">
            <SliderTrack class="ui-slider-track"><SliderRange class="ui-slider-range" /></SliderTrack>
            <SliderThumb class="ui-slider-thumb" :aria-label="label">
                <span class="ui-slider-value" aria-hidden="true">{{ modelValue }}</span>
            </SliderThumb>
        </SliderRoot>
    </div>
</template>

<style scoped>
.ui-slider-field { display: flex; flex: 1; min-width: var(--slider-min-width, 48px); }
.ui-slider-field :deep(.ui-slider) { position: relative; display: flex; flex: 1; min-width: 0; align-items: center; height: var(--slider-row-height, 32px); touch-action: none; }
.ui-slider-field :deep(.ui-slider.is-disabled) { opacity: .5; }
.ui-slider-field :deep(.ui-slider-track) { position: relative; flex: 1; height: 5px; border-radius: 999px; background: var(--cx-step-2); }
.ui-slider-field :deep(.ui-slider-range) { position: absolute; height: 100%; border-radius: inherit; background: var(--cx-gold); }
.ui-slider-field :deep(.ui-slider-thumb) { position: relative; display: block; box-sizing: border-box; width: var(--slider-knob-size, 18px); height: var(--slider-knob-size, 18px); border: 1px solid var(--cx-gold); border-radius: 50%; background: var(--slider-knob-base, var(--cx-card)); cursor: grab; }
.ui-slider-field :deep(.ui-slider.is-disabled .ui-slider-thumb) { cursor: default; }
.ui-slider-field :deep(.ui-slider.is-dragging:not(.is-disabled) .ui-slider-thumb) { cursor: grabbing; }
.ui-slider-field :deep(.ui-slider-thumb:focus-visible) { outline: 2px solid var(--cx-gold); outline-offset: 2px; }
.ui-slider-value { position: absolute; bottom: calc(100% + 5px); left: 50%; z-index: 2; transform: translateX(-50%); padding: 2px 7px; border: 1px solid var(--cx-step-2); border-radius: 6px; background: var(--cx-card); color: var(--cx-letter); font-size: 12px; line-height: 1.4; font-variant-numeric: tabular-nums; white-space: nowrap; pointer-events: none; opacity: 0; }
.ui-slider-field :deep(.ui-slider:not(.is-disabled) .ui-slider-thumb:is(:hover, :focus-visible) .ui-slider-value),
.ui-slider-field :deep(.ui-slider.is-dragging:not(.is-disabled) .ui-slider-value) { opacity: 1; }
@media (prefers-reduced-motion: no-preference) {
    .ui-slider-value { transition: opacity 110ms ease-out; }
}
</style>
