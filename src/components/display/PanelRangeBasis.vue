<template>
    <span class="panel-basis">{{ t('calcPage.panelRangeBasis') }}</span>
</template>

<script setup>
import {useI18n} from '@/i18n/i18n'

const {t} = useI18n()
</script>

<style scoped>
.panel-basis {
    grid-column: 1 / -1;
    justify-self: start;
    padding: 3px 9px;
    border-radius: 6px;
    background: var(--cx-step);
    color: var(--cx-gold);
    font-size: 13px;
}
</style>
