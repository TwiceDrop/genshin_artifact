<template>
    <UiSelect :model-value="modelValue" :label="t('misc.character')" :placeholder="t('misc.character')"
        :options="options" @update:model-value="$emit('update:modelValue', $event)" />
</template>

<script setup>
import { computed } from 'vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import { characterByElement } from '@character'
import { useI18n } from '@/i18n/i18n'

defineProps(['modelValue'])
defineEmits(['update:modelValue'])
const { t, ta } = useI18n()
const elements = ['Pyro', 'Cryo', 'Anemo', 'Electro', 'Hydro', 'Geo', 'Dendro']
const options = computed(() => elements.flatMap(element => characterByElement[element].map(character => ({
    value: character.name, label: ta(character.nameLocale), icon: character.avatar, group: t('ele', element),
}))))
</script>
