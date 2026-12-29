<template>
    <div v-if="owner" role="status" class="calculation-owner">
        <span>账号 {{ owner.name }}（#{{ owner.id }}）正在计算</span>
        <UiButton size="small" :loading="switching" @click="returnToOwner(owner.id)">返回该账号</UiButton>
    </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { changeAccount, useAccountStore } from '@/store/pinia/account'
import { calculationState, showCalculationNotice } from '@/store/calculation-history'
import UiButton from '@/components/ui/UiButton.vue'

const accounts = useAccountStore()
const router = useRouter()
const switching = ref(false)
const owner = computed(() => {
    const job = calculationState.active
    if (!job || job.accountId === accounts.currentAccountId.value) return
    return accounts.allAccounts.find(account => account.id === job.accountId)
})

async function returnToOwner(id: number) {
    switching.value = true
    try {
        await changeAccount(id)
        await router.push('/calculation-history')
    } catch (error) {
        showCalculationNotice('error', String(error))
    } finally {
        switching.value = false
    }
}
</script>

<style scoped>
.calculation-owner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    width: 100%;
    overflow-wrap: anywhere;
    font-size: 14px;
}
</style>
