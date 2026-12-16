<script setup>
import {computed} from 'vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import {MOONLIGHT_SETS, moonLevelOverride} from '../../../beta-data/moonsign.mjs'

const props = defineProps({buffs: {type: Array, required: true}})
const sets = computed(() => props.buffs.filter(b => MOONLIGHT_SETS.includes(b.name)))
const choices = [
    {value: 'auto', label: '自动'}, {value: '0', label: '无'},
    {value: '1', label: '初辉'}, {value: '2', label: '满辉'},
]
const mode = computed(() => {
    // Show a saved zero explicitly, so the user can change it back to automatic.
    const saved = sets.value.find(b => b.config?.[b.name]?.mode != null)
    return String(moonLevelOverride(sets.value) ?? saved?.config[saved.name].mode ?? 'auto')
})

function change(value) {
    // Persist the shared choice on each source so removing either one keeps it.
    for (const buff of sets.value) {
        const params = {...buff.config?.[buff.name]}
        // Retain a legacy two-type declaration unless the user explicitly turns it off.
        if (params.rate !== .2 || value === '0') delete params.rate
        if (value === 'auto') delete params.mode
        else params.mode = Number(value)
        buff.config = {[buff.name]: params}
    }
}
</script>

<template>
    <div v-if="sets.length" class="moonlight-mode">
        <span>月兆状态</span>
        <UiSelect label="月兆状态" :model-value="mode" :options="choices" @update:model-value="change" />
    </div>
</template>

<style scoped>
.moonlight-mode {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 12px;
    align-items: center;
    padding: 8px 0;
    color: var(--cx-letter);
    font-size: 14px;
}
</style>
