<script setup lang="ts">
import UiSlider from '@/components/ui/UiSlider.vue'

defineProps<{ modelValue: number; min: number; max: number; step?: number; disabled?: boolean; label: string }>()
const emit = defineEmits<{ (e: 'update:modelValue', value: number): void }>()
</script>

<template>
    <div class="team-slider">
        <UiSlider :model-value="modelValue" :label="label" :min="min" :max="max" :step="step" :disabled="disabled"
            @update:model-value="emit('update:modelValue', $event)" />
    </div>
</template>

<style scoped>
.team-slider {
    --slider-min-width: 0px;
    --slider-row-height: 22px;
    --slider-knob-size: 18px;
    --slider-knob-base: var(--cx-step);
    display: flex;
    height: 22px;
    min-width: 0;
}
</style>
