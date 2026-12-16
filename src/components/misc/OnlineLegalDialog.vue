<template>
    <UiDialog :model-value="!!document" :title="titles[selected]" width="760px"
        @update:model-value="open => { if (!open) emit('update:document', null) }">
        <p v-if="loading" class="legal-loading" role="status" aria-label="加载中"><i-ep-loading aria-hidden="true" /></p>
        <UiAlert v-else-if="error" tone="error">{{ error }}</UiAlert>
        <div v-else class="legal-text">{{ text }}</div>
    </UiDialog>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue'
import UiAlert from '@/components/ui/UiAlert.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import { loadLegalDocuments } from '@/platform/legal-documents.mjs'

type DocumentKind = 'terms' | 'privacy'
const props = defineProps<{ document: DocumentKind | null }>()
const emit = defineEmits<{ (event: 'update:document', value: DocumentKind | null): void }>()
const titles = { terms: '用户协议', privacy: '隐私政策' }
const selected = ref<DocumentKind>('terms')
const loading = ref(false), error = ref(''), text = ref('')

watch(() => props.document, async (kind, _, onCleanup) => {
    if (!kind) return
    selected.value = kind
    loading.value = true
    error.value = ''
    let current = true
    onCleanup(() => { current = false })
    try {
        const documents = await loadLegalDocuments()
        // 旧缓存和旧服务只替换协议开头的软件自称，保留原文、署名和缓存。
        if (current) text.value = documents[kind].replace(
            /^(欢迎使用|本政策说明)莫娜占卜铺(?=（以下简称「本软件」）)/m, '$1霜月工坊')
    } catch (cause) {
        if (current) error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
        if (current) loading.value = false
    }
}, { immediate: true })
</script>

<style scoped>
.legal-loading { display: grid; place-items: center; min-height: 72px; margin: 0; color: var(--cx-dim); }
.legal-loading svg { width: 20px; height: 20px; }
.legal-text { white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.8; }
@media (prefers-reduced-motion: no-preference) {
    .legal-loading svg { animation: legal-loading 1s linear infinite; }
}
@keyframes legal-loading { to { transform: rotate(360deg); } }
</style>
