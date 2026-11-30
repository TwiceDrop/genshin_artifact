<template>
    <UiDropdownMenu align="start">
        <template #trigger>
            <UiButton ref="trigger" :variant="variant" :disabled="disabled" v-bind="$attrs" data-axis-import>
                导入计算配置 <i-ep-arrow-down aria-hidden="true" />
            </UiButton>
        </template>
        <UiDropdownMenuItem @select="emit('local')">从本地导入</UiDropdownMenuItem>
        <UiDropdownMenuItem @select="emit('online', restoreFocus)">获取在线计算配置</UiDropdownMenuItem>
    </UiDropdownMenu>
</template>

<script lang="ts">
export default { inheritAttrs: false }
</script>

<script setup lang="ts">
import { ref } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDropdownMenu from '@/components/ui/UiDropdownMenu.vue'
import UiDropdownMenuItem from '@/components/ui/UiDropdownMenuItem.vue'

defineProps<{ disabled?: boolean; variant?: 'outline' | 'primary' }>()
const emit = defineEmits<{
    (event: 'local'): void
    (event: 'online', focus: () => boolean): void
}>()
const trigger = ref<InstanceType<typeof UiButton> | null>(null)

function restoreFocus() {
    const button = trigger.value?.$el as HTMLButtonElement | undefined
    if (!button?.isConnected) return false
    button.focus({ preventScroll: true })
    return true
}
</script>
