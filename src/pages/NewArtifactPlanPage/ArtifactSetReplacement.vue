<template>
    <div class="set-replacement">
        <UiButton size="small" aria-haspopup="dialog" :variant="active ? 'primary' : 'outline'"
            :disabled="busy || !slots.length" @click="begin">
            同词条替换
        </UiButton>
        <UiButton v-if="active" size="small" :disabled="busy" @click="emit('restore')">还原套装</UiButton>
        <UiDialog v-model="open" title="同词条替换" width="min(490px, 94vw)">
            <div v-if="open" class="set-choices">
                <div class="set-row all-slots">
                    <strong>整套替换</strong>
                    <SelectArtifactSet :model-value="commonSet" :positions="slots.map(s => s.item.position)"
                        placeholder="选择目标套装" @update:model-value="replaceAll($event as string)" />
                </div>
                <div v-for="{item,index} in slots" :key="item.position" class="set-row">
                    <div class="slot">
                        <img :src="artifactsData[item.setName][item.position].url" alt="" />
                        <div>
                            <strong>{{ t('misc', item.position) }}</strong>
                            <span>{{ ta(artifactsData[item.setName].nameLocale) }}</span>
                        </div>
                    </div>
                    <SelectArtifactSet :model-value="draft[index]" :positions="[item.position]"
                        :placeholder="t('misc', item.position)" @update:model-value="draft[index] = $event as string" />
                </div>
            </div>
            <template #footer>
                <div class="actions">
                    <UiButton @click="open = false">取消</UiButton>
                    <UiButton variant="primary" :disabled="busy || !changed" @click="apply">应用模拟</UiButton>
                </div>
            </template>
        </UiDialog>
    </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { artifactsData } from '@/assets/artifacts'
import SelectArtifactSet from '@/components/select/SelectArtifactSet.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import { useI18n } from '@/i18n/i18n'
import type { IArtifact } from '@/types/artifact'

const props = defineProps<{ items: (IArtifact | null)[], active: boolean, busy?: boolean }>()
const emit = defineEmits<{ apply: [sets: (string | null)[]], restore: [] }>()
const { t, ta } = useI18n()
const open = ref(false)
const draft = ref<string[]>([])
const slots = computed(() => props.items.flatMap((item, index) => item ? [{item, index}] : []))
const changed = computed(() => slots.value.some(({item,index}) => item.setName !== draft.value[index]))
const commonSet = computed(() => {
    const sets = new Set(slots.value.map(({index}) => draft.value[index]))
    return sets.size === 1 ? [...sets][0] : ''
})

function begin() {
    draft.value = props.items.map(item => item?.setName ?? '')
    open.value = true
}
function replaceAll(set: string) {
    for (const {index} of slots.value) draft.value[index] = set
}
function apply() {
    emit('apply', props.items.map((item, index) => item ? draft.value[index] : null))
    open.value = false
}
</script>

<style scoped>
.set-replacement, .actions { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
.actions { justify-content: flex-end; }
.set-row { display: grid; grid-template-columns: minmax(0, 2fr) minmax(0, 3fr); gap: 12px; align-items: center; padding: 8px 0; font-size: 13px; }
.all-slots { padding-bottom: 14px; margin-bottom: 4px; border-bottom: 1px solid var(--cx-step-2); }
.slot { display: flex; align-items: center; gap: 8px; }
.slot img { width: 34px; height: 34px; object-fit: contain; }
.slot div, .set-row :deep(.select-trigger) { min-width: 0; }
.slot span { display: block; color: var(--cx-dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
@media (max-width: 400px) {
    .slot img { display: none; }
    .set-row { grid-template-columns: minmax(0, 1fr) minmax(0, 2fr); gap: 6px; }
}
</style>
