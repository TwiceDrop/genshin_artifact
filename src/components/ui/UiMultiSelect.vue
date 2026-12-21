<script setup lang="ts">
import { computed, ref } from 'vue'
import { DropdownMenuCheckboxItem, DropdownMenuItemIndicator } from 'radix-vue'
import UiButton from './UiButton.vue'
import UiDropdownMenu from './UiDropdownMenu.vue'
import UiSelectedChips from './UiSelectedChips.vue'

const props = defineProps<{
    modelValue: string[]
    label: string
    options: { value: string; label: string; icon?: string }[]
    disabled?: boolean
    limit?: number
    separateChips?: boolean
}>()
const emit = defineEmits<{ (event: 'update:modelValue', value: string[]): void }>()
const trigger = ref<InstanceType<typeof UiButton> | null>(null)
const selectedOptions = computed(() => props.modelValue.flatMap(value => props.options.filter(option => option.value === value)))

function setChecked(value: string, checked: boolean) {
    emit('update:modelValue', checked ? [...props.modelValue, value] : props.modelValue.filter(item => item !== value))
}

function remove(value: string) {
    setChecked(value, false)
    trigger.value?.$el.focus()
}
</script>

<template>
    <div class="multi-select" :class="{'separate-chips': separateChips}" data-slot="multi-select">
        <UiDropdownMenu content-class="ui-multi-select-menu" align="start">
            <template #trigger>
                <UiButton ref="trigger" class="multi-trigger" :aria-label="label" :disabled="disabled">
                    <span v-if="!modelValue.length">{{ label }}</span>
                    <span v-else-if="separateChips">{{ label }} · {{ modelValue.length }}</span>
                    <span v-else />
                    <i-ep-arrow-down aria-hidden="true" />
                </UiButton>
            </template>
            <DropdownMenuCheckboxItem v-for="option in options" :key="option.value" class="multi-option"
                :checked="modelValue.includes(option.value)"
                :disabled="limit !== undefined && modelValue.length >= limit && !modelValue.includes(option.value)"
                @select.prevent @update:checked="setChecked(option.value, $event)">
                <img v-if="option.icon" :src="option.icon" alt="" />
                <span>{{ option.label }}</span>
                <DropdownMenuItemIndicator><i-ep-check aria-hidden="true" /></DropdownMenuItemIndicator>
            </DropdownMenuCheckboxItem>
        </UiDropdownMenu>
        <UiSelectedChips :options="selectedOptions" :disabled="disabled" @remove="remove" />
    </div>
</template>

<style scoped>
.multi-select { display: flex; align-items: center; flex-wrap: wrap; gap: 4px; min-width: 0; min-height: 34px; box-sizing: border-box; }
.multi-trigger { width: 100%; min-width: 0; justify-content: space-between; border-radius: 8px; background: var(--cx-card); color: var(--cx-dim); font-weight: 400; }
.multi-select.separate-chips { display: grid; grid-template-columns: minmax(0, 1fr); }
.multi-select:not(.separate-chips) { position: relative; padding: 4px 30px 4px 7px; }
.multi-select:not(.separate-chips) .multi-trigger { position: absolute; inset: 0; height: 100%; }
.multi-select:not(.separate-chips) .selected-chips { display: contents; }
.multi-select:not(.separate-chips) :deep(.selected-chip) { z-index: 1; }
.multi-option { display: flex; align-items: center; gap: 8px; min-height: 34px; padding: 4px 9px; border-radius: 6px; cursor: pointer; outline: none; }
.multi-option[data-highlighted] { background: var(--cx-step); }
.multi-option[data-state="checked"] { color: var(--cx-gold); }
.multi-option[data-disabled] { opacity: .5; cursor: default; }
.multi-option img { width: 26px; height: 26px; object-fit: contain; }
.multi-option > span:first-of-type { margin-inline-end: auto; }
</style>

<style>
.ui-menu.ui-multi-select-menu { min-width: var(--radix-dropdown-menu-trigger-width); max-width: calc(100vw - 16px); }
</style>
