<script setup lang="ts">
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import {newArtifactSetTypes} from '@/utils/preset'
import type {IConstraint} from '@/types/preset'

type SetTypes = NonNullable<IConstraint['setTypes']>
const props = withDefaults(defineProps<{
    modelValue?: SetTypes
    named: boolean
    disabled?: boolean
}>(), {modelValue: newArtifactSetTypes})
const emit = defineEmits<{(event: 'update:modelValue', value: SetTypes): void}>()

function change(key: keyof SetTypes, checked: boolean) {
    emit('update:modelValue', {...props.modelValue, [key]: checked})
}
</script>

<template>
    <div class="set-modes">
        <UiCheckbox :model-value="modelValue.four" :disabled="disabled" @update:model-value="change('four', $event)">四件套</UiCheckbox>
        <UiCheckbox :model-value="modelValue.pairs" :disabled="disabled" @update:model-value="change('pairs', $event)">2+2</UiCheckbox>
        <UiCheckbox :model-value="!named && modelValue.loose" :disabled="disabled || named" @update:model-value="change('loose', $event)">散件</UiCheckbox>
    </div>
</template>

<style scoped>
.set-modes { display: flex; flex-wrap: wrap; align-items: center; min-width: 0; gap: 6px 16px; }
.set-modes .check-label { min-height: 32px; white-space: nowrap; font-size: var(--set-mode-size, 13px); }
@media (max-width: 550px) {
    .set-modes .check-label { min-height: 36px; }
}
</style>
