<script setup>
import { computed, onActivated, onDeactivated, onUnmounted, ref } from 'vue'
import Gift from '~icons/ep/present'
import Star from '~icons/ep/star-filled'
import Moon from '~icons/ep/moon'
import UiAlert from '@/components/ui/UiAlert.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiEmpty from '@/components/ui/UiEmpty.vue'

const groups = [
    { key: 'sponsors', title: '赞助', icon: Gift, tone: 'rose' },
    { key: 'specialThanks', title: '特别鸣谢', icon: Star, tone: 'gold' },
    { key: 'contributors', title: '突出贡献', icon: Moon, tone: 'sky' },
]
const credits = ref(null)
const failed = ref(false)
const visibleGroups = computed(() => groups.filter(group => credits.value[group.key].length))
let pending

async function loadCredits() {
    pending?.abort()
    const controller = new AbortController()
    pending = controller
    failed.value = false
    credits.value = null
    try {
        const response = await fetch('https://mona.twicedrop.cn/v1/credits', {
            credentials: 'omit', cache: 'no-store', signal: controller.signal,
        })
        if (!response.ok) throw new Error(`在线服务 HTTP ${response.status}`)
        const data = await response.json()
        if (typeof data?.intro !== 'string' || !groups.every(({ key }) => Array.isArray(data[key]))) {
            throw new Error('名单格式不正确')
        }
        if (!controller.signal.aborted) credits.value = data
    } catch (error) {
        if (controller.signal.aborted) return
        console.error('名单加载失败', error)
        failed.value = true
    }
}

onActivated(loadCredits)
onDeactivated(() => pending?.abort())
onUnmounted(() => pending?.abort())
</script>

<template>
    <main class="credits-page cx-scope cx-page-frame" aria-labelledby="credits-title">
        <header class="credits-heading">
            <h1 id="credits-title">感谢名单</h1>
            <p v-if="credits?.intro">{{ credits.intro }}</p>
            <svg viewBox="0 0 160 92" aria-hidden="true">
                <g fill="none" stroke="currentColor" stroke-width="1">
                    <circle cx="80" cy="46" r="41" opacity=".35" />
                    <ellipse cx="80" cy="46" rx="78" ry="18" transform="rotate(-20 80 46)" opacity=".7" />
                </g>
                <path fill="currentColor" d="M88 17a30 30 0 1 0 21 40A28 28 0 0 1 88 17Z" />
                <path fill="currentColor" d="m104 19 3 12 10 4-10 3-3 12-3-12-10-3 10-4zM33 23l2 6 6 2-6 2-2 6-2-6-6-2 6-2zM127 54l2 5 5 2-5 2-2 5-2-5-5-2 5-2z" />
            </svg>
        </header>
        <UiAlert v-if="failed" tone="error">
            名单加载失败 <UiButton size="small" @click="loadCredits">重试</UiButton>
        </UiAlert>
        <div v-else-if="!credits" class="loading" role="status" aria-label="加载中"><i-ep-loading aria-hidden="true" /></div>
        <UiEmpty v-else-if="!visibleGroups.length" description="暂无名单" />
        <div v-else class="credits-grid" :class="{ paired: credits.sponsors.length && credits.specialThanks.length }">
            <section v-for="group in visibleGroups" :key="group.key" class="credit-group"
                :class="[group.key, group.tone]" :aria-labelledby="group.key">
                <h2 :id="group.key">
                    <span class="symbol"><component :is="group.icon" aria-hidden="true" /></span>
                    {{ group.title }}
                    <span class="count">{{ credits[group.key].length }} 位</span>
                </h2>
                <ul>
                    <li v-for="(person, index) in credits[group.key]" :key="index">
                        <bdi>{{ person.name }}</bdi>
                        <span v-if="person.badge" class="badge" :class="person.badgeTone">
                            <Star aria-hidden="true" /><bdi>{{ person.badge }}</bdi>
                        </span>
                        <component :is="group.icon" class="stamp" aria-hidden="true" />
                    </li>
                </ul>
            </section>
        </div>
    </main>
</template>

<style scoped>
.credits-page {
    --cr-rose: #ab3563;
    --cr-gold: #7c5716;
    --cr-sky: #316596;
    max-width: 1120px;
    margin-inline: auto;
    padding: clamp(16px, 3vw, 40px);
    container-type: inline-size;
}
html[data-color-mode="dark"] .credits-page { --cr-rose: #f4a6c3; --cr-gold: var(--cx-stat-gold); --cr-sky: #9cc7ea; }
.rose { --mark: var(--cr-rose); }
.gold { --mark: var(--cr-gold); }
.sky { --mark: var(--cr-sky); }
.credits-heading { position: relative; padding: 10px 176px 10px 0; margin-bottom: 22px; min-height: 92px; }
.credits-heading h1 { margin: 0; font-size: clamp(24px, 3vw, 32px); line-height: 1.3; }
.credits-heading p { margin: 10px 0 0; color: var(--cx-dim); line-height: 1.75; white-space: pre-wrap; overflow-wrap: anywhere; }
.credits-heading svg { position: absolute; right: 0; top: 0; width: 160px; color: var(--cx-gold); }
.credits-grid { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; }
.credits-grid.paired { grid-template-columns: minmax(0, 2fr) minmax(0, 1fr); }
.credit-group {
    --ring: color-mix(in srgb, var(--mark) 24%, var(--cx-card));
    padding: clamp(14px, 2vw, 22px);
    background: color-mix(in srgb, var(--mark) 5%, var(--cx-card));
    border: 1px solid var(--ring);
    border-top: 2px solid var(--mark);
    border-radius: 16px;
}
h2 { display: flex; align-items: center; gap: 10px; margin: 0 0 14px; padding-bottom: 12px; border-bottom: 1px solid var(--ring); font-size: 16px; color: var(--mark); }
.symbol, .count, .badge { background: color-mix(in srgb, var(--mark) 11%, var(--cx-card)); color: var(--mark); }
.symbol { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 9px; }
.count { margin-inline-start: auto; padding: 2px 9px; border-radius: 99px; font-size: 12px; font-variant-numeric: tabular-nums; }
ul { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 9px; list-style: none; margin: 0; padding: 0; }
.paired .specialThanks ul { grid-template-columns: minmax(0, 1fr); }
.contributors { grid-column: 1 / -1; }
.contributors ul { grid-template-columns: repeat(4, minmax(0, 1fr)); }
li {
    position: relative; display: flex; flex-direction: column; align-items: flex-start; justify-content: center;
    gap: 5px; padding: 10px 30px 10px 12px; background: var(--cx-card);
    border: 1px solid var(--ring); border-inline-start: 3px solid color-mix(in srgb, var(--mark) 60%, var(--cx-card));
    border-radius: 10px; font-size: 14px; font-weight: 600; line-height: 1.45; overflow-wrap: anywhere;
}
.stamp { position: absolute; top: 9px; right: 9px; color: var(--mark); opacity: .45; }
.badge {
    display: inline-flex; align-items: center; gap: 4px; box-sizing: border-box; max-width: 100%;
    padding: 2px 7px; border-radius: 14px; font-size: 12px;
    border: 1px solid color-mix(in srgb, var(--mark) 28%, var(--cx-card));
}
.badge svg { flex: none; }
.loading { display: grid; place-items: center; min-height: 140px; font-size: 24px; color: var(--cx-gold); }
@media (prefers-reduced-motion: no-preference) {
    .loading svg { animation: spin 1s linear infinite; }
    @keyframes spin { to { transform: rotate(360deg); } }
}
@container (max-width: 760px) {
    .credits-grid.paired { grid-template-columns: minmax(0, 1fr); }
    .paired .specialThanks ul { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .contributors ul { grid-template-columns: repeat(3, minmax(0, 1fr)); }
}
@container (max-width: 580px) {
    .credits-heading { padding: 0; min-height: 0; }
    .credits-heading svg { width: 64px; }
    .credits-heading h1 { padding-right: 72px; }
    ul, .paired .specialThanks ul { grid-template-columns: minmax(0, 1fr); }
    .contributors ul { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
@container (max-width: 280px) {
    .contributors ul { grid-template-columns: minmax(0, 1fr); }
}
</style>
