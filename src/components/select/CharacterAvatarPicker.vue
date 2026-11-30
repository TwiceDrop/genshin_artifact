<template>
    <div class="character-picker-controls">
        <UiButton ref="trigger" class="character-trigger" :aria-label="selected ? `${title} ${selected.label}` : title"
            aria-haspopup="dialog" :aria-expanded="open" @click="open = true">
            <img v-if="selected" :src="selected.avatar" alt="" />
            <span>{{ selected?.label ?? placeholder }}</span>
        </UiButton>
        <UiButton v-if="clearable && selected" class="character-clear" :aria-label="`清除${title}`" @click="clear">
            <i-ep-close aria-hidden="true" />
        </UiButton>
    </div>

    <UiDialog v-model="open" :title="title" width="760px" :return-focus="returnFocus" v-slot="{ animateHeightChange }">
        <CharacterAvatarOptions :options="options" :selected="modelValue" :animate-height-change="animateHeightChange" @select="select" />
    </UiDialog>
</template>

<script setup lang="ts">
import { computed, onDeactivated, ref } from 'vue'
import CharacterAvatarOptions, { type CharacterOption } from './CharacterAvatarOptions.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'

const props = defineProps<{
    modelValue: string
    options: CharacterOption[]
    title: string
    placeholder: string
    clearable?: boolean
}>()
const emit = defineEmits<{ (event: 'update:modelValue', value: string): void }>()

const open = ref(false)
const trigger = ref<InstanceType<typeof UiButton> | null>(null)
const selected = computed(() => props.options.find(option => option.value === props.modelValue))

onDeactivated(() => { open.value = false })

function returnFocus() {
    trigger.value?.$el.focus()
}

function clear() {
    emit('update:modelValue', '')
    returnFocus()
}

function select(value: string) {
    emit('update:modelValue', value)
    open.value = false
}
</script>

<style scoped>
.character-picker-controls { display: inline-flex; align-items: stretch; gap: 4px; max-width: 100%; }
.character-trigger { flex: 1; min-width: 0; justify-content: flex-start; }
.character-trigger img { flex: none; width: 26px; height: 26px; object-fit: cover; border-radius: 5px; }
.character-trigger span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.character-clear { padding-inline: 9px; }
</style>
