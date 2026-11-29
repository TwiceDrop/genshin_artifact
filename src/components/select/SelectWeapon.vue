<template>
    <UiSelect :model-value="modelValue" :label="t('misc.weapon')" :placeholder="t('misc.weapon')"
        :options="options" @update:model-value="$emit('update:modelValue', $event)" />
</template>

<script setup>
import { computed } from 'vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import { weaponByType } from '@weapon'
import { useI18n } from '@/i18n/i18n'

const props = defineProps({ type: { default: 'Bow' }, modelValue: {} })
defineEmits(['update:modelValue'])
const { t, ta } = useI18n()
const options = computed(() => (weaponByType[props.type] ?? []).map(weapon => ({
    value: weapon.name, label: ta(weapon.nameLocale), icon: weapon.url,
})))
</script>
