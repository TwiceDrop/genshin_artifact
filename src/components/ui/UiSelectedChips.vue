<script setup lang="ts">
import UiButton from './UiButton.vue'

defineProps<{options: {value: string, label: string}[], disabled?: boolean}>()
const emit = defineEmits<{(event: 'remove', value: string): void}>()
</script>

<template>
    <div v-if="options.length" class="selected-chips">
        <UiButton v-for="option in options" :key="option.value" size="small" class="selected-chip"
            :disabled="disabled" :aria-label="option.label + ' · ×'" @click="emit('remove', option.value)">
            {{ option.label }} <i-ep-close aria-hidden="true" />
        </UiButton>
    </div>
</template>

<style scoped>
/* Scroll only the selected names. The trigger and its arrow stay outside. */
.selected-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    min-width: 0;
    max-width: 100%;
    max-height: 104px;
    overflow-y: auto;
}
.selected-chip[data-slot="button"] {
    min-width: 0;
    max-width: 100%;
    min-height: 24px;
    font-size: 12px;
    height: auto;
    padding: 2px 5px;
    white-space: normal;
    overflow-wrap: anywhere;
}
.selected-chip:focus-visible { outline-offset: -2px; }
.selected-chip svg { flex: none; }
</style>
