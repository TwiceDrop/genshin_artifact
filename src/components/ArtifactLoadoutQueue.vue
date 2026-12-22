<script setup>
import { computed, ref, watch } from 'vue'
import UiButton from './ui/UiButton.vue'
import UiAlert from './ui/UiAlert.vue'
import UiDialog from './ui/UiDialog.vue'
import characters from '@/assets/_gen_character'
import { downloadString } from '@/utils/common'
import { loadouts, queueOpen, queueError, running, busy, canLaunch, chooseBetterGI,
    launchLoadout, stopLoadout } from '@/store/artifact-loadout.mjs'

const slots = { flower:'生之花', plume:'死之羽', sands:'时之沙', goblet:'空之杯', circlet:'理之冠' }
const states = {queued:'等待 BetterGI', running:'换装中', failed:'换装失败', success:'换装完成', cancelled:'已停止'}
const path = ref('')
const locating = ref(false)
const confirming = ref(false)
const entries = computed(() => loadouts.value.entries)
const result = computed(() => loadouts.value.result.value)
const conflicts = computed(() => loadouts.value.conflicts())
const disabled = computed(() => busy.value || !entries.value.length || conflicts.value.length > 0)
const rows = computed(() => entries.value.map(({role}) => {
    const sets = new Map()
    for (const piece of role.artifacts) sets.set(piece.setName, (sets.get(piece.setName) || 0) + 1)
    const summary = [...sets].sort((a,b) => b[1]-a[1]).map(([name,n]) => name+' ×'+n).join(' · ')
    const outcome = result.value?.characters?.find(c => c.id === role.id)
    const count = state => outcome?.artifacts.filter(a => a.status === state).length
    const current = result.value?.current
    const progress = outcome && '穿戴 ' + count('equipped') + ' · 跳过 ' + count('already-equipped')
    const status = outcome?.verified ? '已核对' : current?.character === role.name
        ? [states[result.value.status], slots[current.slot]].filter(Boolean).join(' · ')
        : result.value ? '未执行' : ''
    return {role, summary, progress, status, verified:outcome?.verified}
}))

watch(loadouts, () => { queueOpen.value = false; confirming.value = false; queueError.value = '' })
watch(queueOpen, open => { if (!open) confirming.value = false })

function change(id) {
    if (id) loadouts.value.remove(id)
    else loadouts.value.clear()
    loadouts.value.result.value = null
    queueError.value = ''
}
async function exportPlan() {
    try {
        await downloadString(JSON.stringify(loadouts.value.plan(), null, 2), 'application/json', 'plan.json')
    } catch (e) { queueError.value = String(e.message ?? e) }
}
async function locate(choose) {
    locating.value = true
    if (!choose) path.value = ''
    queueError.value = ''
    try {
        const found = await chooseBetterGI(choose)
        if (found) path.value = found
        if (!path.value) queueError.value = '游戏内穿戴需要 BetterGI 0.68.0，请选择 BetterGI.exe。'
    } catch (e) {
        path.value = ''
        queueError.value = String(e.message ?? e)
    } finally { locating.value = false }
}
async function confirm() {
    confirming.value = true
    await locate(false)
}
function start() {
    confirming.value = false
    launchLoadout(path.value)
}
</script>

<template>
    <UiDialog v-model="queueOpen" title="换装队列" width="680px" focus-container>
        <template #title-icon><i-ep-list aria-hidden="true" /></template>
        <div class="queue">
            <header>
                <strong>{{ entries.length }} 个角色 · {{ entries.length * 5 }} 件圣遗物</strong>
                <UiButton size="small" :disabled="busy || !entries.length || confirming" @click="change()">清空队列</UiButton>
            </header>
            <UiAlert v-for="conflict in conflicts" :key="conflict.id" tone="error">
                {{ slots[conflict.slot] }} #{{ conflict.id }} 冲突 · {{ conflict.owners.join('、') }}
            </UiAlert>
            <article v-for="{role, summary, progress, status, verified} in rows" :key="role.id">
                <img :src="characters[role.id].avatar" alt="" />
                <div class="build">
                    <strong>{{ role.name }}</strong>
                    <span>{{ summary }}</span>
                    <span v-if="progress">{{ progress }}</span>
                </div>
                <b v-if="status" :class="{verified}">{{ status }}</b>
                <UiButton v-if="!busy && !confirming" size="small" :aria-label="'移除'+role.name" @click="change(role.id)">移除</UiButton>
            </article>
            <div v-if="result" role="status" class="outcome">
                <strong>{{ states[result.status] }}</strong>
                <span v-if="result.error">{{ result.stage }} · {{ result.error }}</span>
            </div>
            <template v-if="confirming">
                <UiAlert tone="warning">将通过 BetterGI 依次穿戴，可能替换其他角色的圣遗物。模拟操作存在账号风险。</UiAlert>
                <div class="location">
                    <span>{{ path }}</span>
                    <UiButton size="small" :loading="locating" @click="locate(true)">选择 BetterGI.exe</UiButton>
                </div>
            </template>
            <UiAlert v-if="queueError" tone="error">{{ queueError }}</UiAlert>
        </div>
        <template #footer>
            <div class="actions">
                <UiButton v-if="running" variant="danger" @click="stopLoadout">停止换装</UiButton>
                <template v-else-if="confirming">
                    <UiButton @click="confirming=false">取消</UiButton>
                    <UiButton variant="primary" :disabled="!path || locating || disabled" @click="start">开始换装</UiButton>
                </template>
                <template v-else>
                    <UiButton :disabled="disabled" @click="exportPlan"><i-ep-download />导出配装 JSON</UiButton>
                    <UiButton v-if="canLaunch" variant="primary" :disabled="disabled" @click="confirm">
                        <i-ep-video-play />一键穿戴全部角色
                    </UiButton>
                </template>
            </div>
        </template>
    </UiDialog>
</template>

<style scoped>
.queue, .build, .outcome { display: grid; gap: 10px; min-width: 0; }
header, article, .actions, .location { display: flex; gap: 10px; align-items: center; }
header, .location { justify-content: space-between; }
header, article, .outcome { font-size: 14px; }
header { color: var(--cx-dim); }
article { padding: 12px; border-radius: 10px; background: var(--cx-step); border: 1px solid var(--cx-step-2); }
article img { width: 44px; height: 44px; border-radius: 50%; background: var(--cx-step-2); }
.build { flex: 1; gap: 4px; }
.build strong { font-size: 15px; }
.build span, .location span { color: var(--cx-dim); font-size: 12px; line-height: 1.5; overflow-wrap: anywhere; }
article b { color: var(--cx-gold); font-size: 12px; }
article .verified { color: var(--cx-down); }
.outcome { gap: 4px; overflow-wrap: anywhere; }
.outcome span { color: var(--cx-up); }
.actions { justify-content: flex-end; flex-wrap: wrap; }
.location button, article button { flex: none; }
@media (max-width: 520px) {
    article { padding: 9px; gap: 8px; flex-wrap: wrap; }
    .build { flex-basis: 50%; }
    .location { flex-wrap: wrap; }
}
</style>
