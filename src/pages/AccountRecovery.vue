<script setup lang="ts">
import { ref } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import { saveText } from '@/platform/native.mjs'
import { accountProtection as guard, rollbackMessage } from '@/store/account-protection.mjs'

const busy = ref('')
const error = ref('')
async function perform(action: 'current' | 'previous' | 'recover') {
    if (busy.value) return
    busy.value = action
    error.value = ''
    try {
        if (action === 'recover') {
            await guard.recover()
            location.reload()
            return
        }
        const pack = guard[action]
        await saveText(JSON.stringify(pack), 'application/json', '霜月工坊-' + action + '-' + pack.backupId + '.json')
    } catch (cause) {
        console.error('Account recovery', action, cause)
        error.value = cause instanceof Error ? cause.message : String(cause)
    }
    busy.value = ''
}
</script>

<template>
    <main class="recovery">
        <section>
            <p role="alert">{{ rollbackMessage }}</p>
            <UiButton :disabled="!!busy || !guard.current" :loading="busy === 'current'" @click="perform('current')">导出当前存档</UiButton>
            <UiButton :disabled="!!busy || !guard.previous" :loading="busy === 'previous'" @click="perform('previous')">导出上次备份</UiButton>
            <UiButton variant="primary" :disabled="!!busy || !guard.canRecover" :loading="busy === 'recover'" @click="perform('recover')">恢复为新账号</UiButton>
            <p v-if="error" role="alert">{{ error }}</p>
        </section>
    </main>
</template>

<style scoped>
.recovery { display: grid; place-items: center; height: 100dvh; padding: 24px; box-sizing: border-box; overflow: auto; }
section { max-width: 26rem; display: grid; gap: 14px; line-height: 1.7; overflow-wrap: anywhere; }
section button { min-height: 46px; }
</style>
