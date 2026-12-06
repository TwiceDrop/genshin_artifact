<script setup lang="ts">
import { computed } from 'vue'
import UiSelect from '@/components/ui/UiSelect.vue'

const props = defineProps<{
    modelValue?: string
    label: string
    useUiSelect?: boolean
    levelGroups: [string, (string | { value: string; label: string })[]][]
}>()
const emit = defineEmits<{ (event: 'update:modelValue', value: string): void }>()
const groups = computed(() => props.levelGroups.map(([label, levels]) => ({
    label,
    options: levels.map(level => typeof level === 'string' ? { value: level, label: level } : level),
})))
const options = computed(() => groups.value.flatMap(({ label, options }) => options.map(option => ({ ...option, group: label }))))
</script>

<template>
    <UiSelect :model-value="modelValue" :label="label" :options="options"
        @update:model-value="emit('update:modelValue', $event)" />

</template>
