<template>
    <CharacterAvatarOptions :options="options" :added="added" :selected="selected" :animate-height-change="animateHeightChange"
        @select="emit('select', $event)" />
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { characterByElement } from '@character'
import { useI18n } from '@/i18n/i18n'
import { isPickerCharacter } from '@/import/character-summary.mjs'
import CharacterAvatarOptions from './CharacterAvatarOptions.vue'

defineProps<{
    added?: ReadonlySet<string>
    selected?: string
    animateHeightChange: (update: () => void) => Promise<void>
}>()
const emit = defineEmits<{ (event: 'select', name: string): void }>()
const { ta } = useI18n()
const characters = Object.values(characterByElement).flat().filter(character => isPickerCharacter(character.name))
const options = computed(() => characters.map(character => ({
    value: character.name,
    label: ta(character.nameLocale),
    avatar: character.avatar,
    element: character.element,
    star: character.star,
})))
</script>
