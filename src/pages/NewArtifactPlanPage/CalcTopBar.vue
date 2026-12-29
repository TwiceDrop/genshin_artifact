<template>
    <header class="calc-top-bar" data-tour="calc.top-actions">
        <div class="calc-top-leading">
            <div class="calc-top-heading">
                <h2 class="calc-top-title">单次计算</h2>
                <PageGuideButton v-if="!simple" guide-id="detail-calculate" />
                <slot name="mode" />
            </div>
            <div v-if="!simple" class="calc-top-preset" data-tour="calc.preset">
                <slot name="preset" />
            </div>
        </div>
        <template v-if="!simple">
        <button type="button" class="calc-top-chip calc-top-target" data-tour="calc.target" aria-haspopup="dialog" @click="emit('target')">
            <small>配装目标</small>
            <b>{{ targetLabel }}</b>
            <icon-ep-arrow-down aria-hidden="true" />
        </button>
        <slot name="dsl" />
        <span class="calc-top-spacer"></span>
        <div class="calc-top-settings" data-tour="calc.settings">
            <button v-if="autoEquipVisible" type="button" class="calc-top-chip" @click="emit('calculation-settings')">计算设置</button>
            <button type="button" class="calc-top-chip" @click="emit('artifact-settings')">圣遗物设置</button>
        </div>
        <button v-if="autoEquipVisible" type="button" class="calc-top-run" data-tour="calc.run" :disabled="running" @click="emit('run')">
            <icon-ep-loading v-if="running" class="calc-top-spin" aria-hidden="true" />
            <span v-else aria-hidden="true">✦</span>
            {{ running ? '计算中' : '自动配装' }}
        </button>
        </template>
        <CalculationOwnerNotice />
    </header>
</template>

<script setup lang="ts">
import PageGuideButton from "@/onboarding/PageGuideButton.vue"
import CalculationOwnerNotice from '@/components/CalculationOwnerNotice.vue'
import {autoEquipVisible} from '@/store/auto-equip.mjs'
import IconEpArrowDown from "~icons/ep/arrow-down"
import IconEpLoading from "~icons/ep/loading"

defineProps<{ targetLabel: string, running: boolean, simple?: boolean }>()
const emit = defineEmits<{
    (e: "target"): void
    (e: "calculation-settings"): void
    (e: "artifact-settings"): void
    (e: "run"): void
}>()
</script>

<style lang="scss" scoped>
.calc-top-bar {
    position: sticky;
    top: 0;
    z-index: 6;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px 12px;
    padding: 14px 0;
    margin-bottom: 8px;
    background: var(--cx-ground);
}

.calc-top-leading, .calc-top-heading {
    display: flex;
    align-items: center;
}

.calc-top-leading {
    gap: 12px;
    min-width: 0;
    max-width: 100%;
}

.calc-top-heading {
    flex: none;
    gap: 8px;
}

.calc-top-title {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
    color: var(--cx-letter);
}

.calc-top-preset {
    display: flex;
    max-width: 100%;
    align-items: center;
    gap: 8px;
}

.calc-top-chip {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 14px;
    border: 0;
    border-radius: 10px;
    background: var(--cx-card);
    color: var(--cx-letter);
    font: inherit;
    cursor: pointer;
    transition: background-color .15s ease;

    small {
        color: var(--cx-dim);
        font-size: 12px;
        white-space: nowrap;
    }

    b {
        max-width: 16em;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font-weight: 600;
    }

    &:hover {
        background: var(--cx-step-2);
    }

    &:focus-visible {
        outline: 2px solid var(--cx-gold);
        outline-offset: 2px;
    }
}

.calc-top-settings {display: flex; flex-wrap: wrap; gap: 10px 12px;}

.calc-top-spacer {
    flex: 1;
}

.calc-top-run {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 42px;
    padding: 0 22px;
    border: 0;
    border-radius: 999px;
    background: var(--cx-gold);
    color: var(--cx-gold-on);
    font: inherit;
    font-size: 15px;
    font-weight: 700;
    cursor: pointer;
    transition: filter .15s ease, transform .15s ease;

    &:hover:not(:disabled) {
        filter: brightness(1.08);
    }

    &:active:not(:disabled) {
        transform: scale(.97);
    }

    &:disabled {
        cursor: progress;
        opacity: .75;
    }

    &:focus-visible {
        outline: 2px solid var(--cx-letter);
        outline-offset: 2px;
    }
}

.calc-top-spin {
    animation: calc-top-spin 1s linear infinite;
}

@keyframes calc-top-spin {
    to {
        transform: rotate(360deg);
    }
}

@media (prefers-reduced-motion: reduce) {
    .calc-top-run,
    .calc-top-chip {
        transition: none;
    }

    .calc-top-spin {
        animation: none;
    }
}

// 手机上站点顶栏固定在最上方（48px），顶部条吸在它下面
@media (max-width: 767px) {
    .calc-top-bar {
        top: 48px;
        padding: 10px 0;
    }
}

// 窄屏：标题、引导和预设同排，设置与配装操作按可用宽度换行。
@container single-calculator (max-width: 820px) {
    .calc-top-leading {
        flex: 1 1 100%;
        flex-wrap: wrap;
    }
    .calc-top-heading { flex-wrap: wrap; flex: 1 1 auto; }

    .calc-top-chip b {
        max-width: 8em;
    }

    .calc-top-preset {
        flex: 1;
        min-width: 0;
    }

    .calc-top-spacer {
        display: none;
    }

    .calc-top-target {
        flex: 1 1 0;
        min-width: 0;
    }

    .calc-top-run {
        padding: 0 18px;
    }
}
</style>
