<template>
    <UiDialog :model-value="modelValue" title="获取在线计算配置" width="880px" :return-focus="returnFocus"
        @update:model-value="emit('update:modelValue', $event)">
        <template #toolbar="{ animateHeightChange }">
            <div class="axis-filters">
                <CharacterElementFilter :model-value="element" @update:model-value="value => setElement(value, animateHeightChange)" />
                <UiSearchInput v-model="search" placeholder="搜索名称、描述或角色" />
            </div>
        </template>
        <template #default="{ animateHeightChange }">
            <div v-if="error" class="axis-error">
                <UiAlert tone="error">{{ error }}</UiAlert>
                <UiButton v-if="loadFailed" size="small" @click="loadEntries">重试</UiButton>
            </div>
            <SimpleLoading v-if="loading" />
            <CharacterResultsTransition v-else-if="!loadFailed">
                <ul v-if="filtered.length" :key="element" class="axis-list">
                    <li v-for="entry in filtered" :key="entry.id" class="axis-card">
                        <h3>{{ entry.title }}</h3>
                        <p v-if="entry.description" class="axis-description">{{ entry.description }}</p>
                        <ul class="axis-members" aria-label="队伍角色">
                            <li v-for="role in entry.roles" :key="role.id">
                                <UiAvatar class="axis-avatar" :src="role.avatar">{{ role.name.slice(0, 2) }}</UiAvatar>
                                <span>{{ role.name }}</span>
                            </li>
                        </ul>
                        <UiButton size="small" variant="primary" class="axis-import" :aria-label="`导入${entry.title}`"
                            :disabled="disabled || importing !== ''" :loading="importing === entry.id" @click="pick(entry.id)">导入</UiButton>
                    </li>
                </ul>
                <div v-else :key="'empty-' + element" class="axis-empty">
                    <p role="status">{{ entries.length ? '暂无结果' : '暂无数据' }}</p>
                    <UiButton v-if="entries.length" size="small" @click="resetFilters(animateHeightChange)">重置</UiButton>
                </div>
            </CharacterResultsTransition>
        </template>
    </UiDialog>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { characterData } from '@/assets/character'
import { useI18n } from '@/i18n/i18n'
import { loadOnlineAxisCatalog } from '@/platform/online-axis-catalog.mjs'
import SimpleLoading from '@/components/loading/SimpleLoading.vue'
import CharacterElementFilter from '@/components/select/CharacterElementFilter.vue'
import CharacterResultsTransition from '@/components/select/CharacterResultsTransition.vue'
import UiAlert from '@/components/ui/UiAlert.vue'
import UiAvatar from '@/components/ui/UiAvatar.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiSearchInput from '@/components/ui/UiSearchInput.vue'

interface AxisEntry { id: string; title: string; description: string; characters: string[] }
type HeightAnimator = (update: () => void) => Promise<void>
const props = defineProps<{
    modelValue: boolean
    disabled: boolean
    importEntry: (id: string, signal: AbortSignal) => Promise<boolean>
    returnFocus: () => void
}>()
const emit = defineEmits<{ (event: 'update:modelValue', value: boolean): void }>()
const { ta } = useI18n()
const entries = ref<AxisEntry[]>([]), search = ref(''), element = ref('all')
const loading = ref(false), loadFailed = ref(false), importing = ref(''), error = ref('')
let listRequest: AbortController | undefined, detailRequest: AbortController | undefined

const indexedEntries = computed(() => entries.value.map(entry => {
    const roles = entry.characters.map(id => {
        const role = characterData[id]
        return { id, avatar: role?.avatar, element: role?.element, name: role ? ta(role.nameLocale) : id }
    })
    return { ...entry, roles, searchText: [entry.title, entry.description, ...roles.flatMap(role => [role.name, role.id])].join(' ').toLowerCase() }
}))
const filtered = computed(() => {
    const terms = search.value.trim().toLowerCase().split(/\s+/).filter(Boolean)
    return indexedEntries.value.filter(entry => (element.value === 'all' || entry.roles.some(role => role.element === element.value))
        && terms.every(term => entry.searchText.includes(term)))
})

function setElement(value: string, animate: HeightAnimator) {
    if (element.value !== value) void animate(() => { element.value = value })
}
function resetFilters(animate: HeightAnimator) {
    void animate(() => { element.value = 'all'; search.value = '' })
}

function cancelRequests() {
    listRequest?.abort()
    detailRequest?.abort()
    importing.value = ''
}

async function loadEntries() {
    listRequest?.abort()
    const request = new AbortController()
    listRequest = request
    loading.value = true
    loadFailed.value = false
    error.value = ''
    try {
        const data = await loadOnlineAxisCatalog(request.signal)
        if (!request.signal.aborted) entries.value = data.entries
    } catch (e) {
        if (!request.signal.aborted) {
            console.error(e)
            loadFailed.value = true
            error.value = e instanceof Error ? e.message : String(e)
        }
    } finally {
        if (!request.signal.aborted) loading.value = false
    }
}

async function pick(id: string) {
    if (props.disabled || importing.value) return
    const request = new AbortController()
    detailRequest = request
    importing.value = id
    error.value = ''
    try {
        if (await props.importEntry(id, request.signal) && !request.signal.aborted) emit('update:modelValue', false)
    } catch (e) {
        if (!request.signal.aborted) {
            console.error(e)
            error.value = e instanceof Error ? e.message : String(e)
        }
    } finally {
        if (!request.signal.aborted) importing.value = ''
    }
}

watch(() => props.modelValue, open => {
    if (!open) { cancelRequests(); return }
    entries.value = []
    element.value = 'all'
    search.value = ''
    void loadEntries()
}, { immediate: true })
onBeforeUnmount(cancelRequests)
</script>

<style scoped>
.axis-filters, .axis-error { display: grid; gap: 10px; }
.axis-error { justify-items: start; margin-bottom: 12px; }
.axis-list, .axis-members { list-style: none; margin: 0; padding: 0; }
.axis-list { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 330px), 1fr)); gap: 12px; }
.axis-card { display: flex; flex-direction: column; gap: 10px; min-width: 0; padding: 14px; border: 1px solid var(--cx-step-2); border-radius: 12px; background: var(--cx-step); }
.axis-card h3 { margin: 0; font-size: 17px; overflow-wrap: anywhere; }
.axis-description { margin: 0; color: var(--cx-dim); white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.55; }
.axis-members { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 6px; margin-top: auto; }
.axis-members li { display: grid; justify-items: center; align-content: start; gap: 5px; min-width: 0; color: var(--cx-letter); text-align: center; font-size: 12px; overflow-wrap: anywhere; }
.axis-avatar { width: 42px; height: 42px; max-width: 100%; }
.axis-import { align-self: end; }
.axis-empty { display: grid; justify-items: center; gap: 8px; padding: 24px 0; color: var(--cx-dim); }
.axis-empty p { margin: 0; }
</style>
