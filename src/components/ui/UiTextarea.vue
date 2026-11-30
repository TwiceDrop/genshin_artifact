<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ modelValue: string }>()
const emit = defineEmits<{ (event: 'update:modelValue', value: string): void }>()
const value = computed({
    get: () => props.modelValue,
    set: value => emit('update:modelValue', value),
})
</script>

<template>
    <textarea v-model="value" class="ui-textarea" data-slot="textarea" />
</template>

<style scoped>
.ui-textarea { width: 100%; min-width: 0; box-sizing: border-box; border: 1px solid var(--cx-step-2); border-radius: 8px; padding: 8px 10px; background: var(--cx-card); color: var(--cx-letter); font: inherit; line-height: 1.6; resize: vertical; }
.ui-textarea:focus-visible { outline: 2px solid var(--cx-gold); outline-offset: -2px; }
.ui-textarea::placeholder { color: var(--cx-dim); }
</style>
