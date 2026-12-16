<template>
    <section class="selected-buff-groups" aria-label="已添加的 BUFF">
        <div class="buff-toolbar">
            <label class="field-toggle">
                <UiSwitch :model-value="polestarEnabled" aria-label="启用极星辉域"
                    @update:model-value="emit('update:polestarEnabled', $event)" />
                启用极星辉域
            </label>
            <div class="field-stacks">
                <span>极星辉域层数</span>
                <UiNumberField :model-value="polestarStacks" :min="0" :max="12" :disabled="!polestarEnabled"
                    label="极星辉域层数" @update:model-value="$event !== null && emit('update:polestarStacks', $event)" />
            </div>
            <MoonlightMode class="shared-moonlight" :buffs="buckets.Artifact" />
            <UiButton class="add-buff" variant="primary" @click="emit('add')"><i-ep-plus aria-hidden="true" />添加BUFF</UiButton>
        </div>
        <div v-if="$slots['character-controls']" class="character-controls"><slot name="character-controls" /></div>
        <div v-if="buffs.length" class="buff-filters" role="group" aria-label="BUFF">
            <button v-for="filter in filters" :key="filter.key" type="button"
                :aria-pressed="active === filter.key" @click="active = filter.key">
                {{ filter.label }} <span>{{ filter.count }}</span>
            </button>
        </div>
        <p v-else class="buff-empty">无BUFF</p>
        <AccordionRoot v-if="visibleGroups.length" v-model="expanded" type="multiple"
            class="buff-sources" :class="{ paired: visibleGroups.length > 1 }">
            <AccordionItem v-for="group in visibleGroups" :key="group.key" :value="group.key"
                class="buff-source" :data-source="group.category">
                <AccordionHeader as="div">
                    <AccordionTrigger class="selected-buff-trigger">
                        <img v-if="group.badge" :src="group.badge" alt="" />
                        <strong>{{ group.label }}</strong>
                        <span>{{ group.buffs.filter(isBuffEnabled).length }} / {{ group.buffs.length }} 项启用</span>
                        <i-ep-arrow-down class="selected-buff-chevron" aria-hidden="true" />
                    </AccordionTrigger>
                </AccordionHeader>
                <AccordionContent>
                    <div v-for="buff in group.buffs" :key="buff.id" class="buff-entry">
                        <slot :buff="buff" :owner="group.owner" />
                    </div>
                </AccordionContent>
            </AccordionItem>
        </AccordionRoot>
    </section>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { AccordionContent, AccordionHeader, AccordionItem, AccordionRoot, AccordionTrigger } from 'radix-vue'
import UiSwitch from '@/components/ui/UiSwitch.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiNumberField from '@/components/ui/UiNumberField.vue'
import MoonlightMode from './MoonlightMode.vue'
import { buffData } from '@/assets/buff'
import characters from '@/assets/_gen_character'
import { useI18n } from '@/i18n/i18n'
import rules from '@/algorithms/buff-groups/ownership.json'
import { groupSelectedBuffs, isBuffEnabled, buffColumnKey, BUFF_COLUMNS } from '@/algorithms/buff-groups/index.mjs'

const props = defineProps({
    buffs: { type: Array, required: true },
    collapsedGroups: Array,
    polestarEnabled: Boolean,
    polestarStacks: Number,
})
const emit = defineEmits(['update:collapsedGroups', 'update:polestarEnabled', 'update:polestarStacks', 'add'])
const { t, ta } = useI18n()
const active = ref('All')
const buckets = computed(() => {
    const result = { Character: [], Weapon: [], Artifact: [], Common: [] }
    for (const buff of props.buffs) {
        // Unknown entries in old presets must still be removable.
        result[buffColumnKey(buffData[buff.name]?.genre)].push(buff)
    }
    return result
})
const categories = computed(() => BUFF_COLUMNS.map(([key, label]) => ({
    key, label, count: buckets.value[key].length,
})).filter(category => category.count))
const filters = computed(() => [{ key: 'All', label: '全部', count: props.buffs.length }, ...categories.value])
const groups = computed(() => {
    const {characters: owners, other} = groupSelectedBuffs(buckets.value.Character, buffData, rules)
    const result = owners.map(({character, buffs}) => {
        const label = characters[character] ? ta(characters[character].nameLocale) : '旅行者 · 通用'
        return { key: character, category: 'Character', owner: label, label, buffs, badge: buffData[buffs[0].name].badge }
    })
    for (const {key, label} of categories.value) {
        let buffs = key === 'Character' ? other : buckets.value[key]
        if (key === 'Common') {
            const resonance = buffs.filter(buff => buffData[buff.name]?.genre === 'Resonance')
            if (resonance.length) result.push({ key: 'Resonance', category: key, label: t('buffGenre', 'Resonance'), buffs: resonance })
            buffs = buffs.filter(buff => buffData[buff.name]?.genre !== 'Resonance')
        }
        if (buffs.length) result.push({ key, category: key, label, buffs })
    }
    return result
})
const visibleGroups = computed(() => groups.value.filter(g => active.value === 'All' || g.category === active.value))
const groupNames = computed(() => groups.value.map(group => group.key))
const localCollapsed = ref([])
const collapsed = computed({
    get: () => props.collapsedGroups ?? localCollapsed.value,
    set: names => {
        if (props.collapsedGroups === undefined) localCollapsed.value = names
        else emit('update:collapsedGroups', names)
    },
})
const expanded = computed({
    get: () => groupNames.value.filter(name => !collapsed.value.includes(name)),
    set: names => { collapsed.value = groupNames.value.filter(name => !names.includes(name)) },
})
watch(groupNames, names => {
    const available = collapsed.value.filter(name => names.includes(name))
    if (available.length !== collapsed.value.length) collapsed.value = available
}, { immediate: true })
// Show additions from other categories, and leave a category when its last item is removed.
watch(() => props.buffs.length, (count, previous) => {
    if (count > previous || !visibleGroups.value.length) active.value = 'All'
})
</script>

<style scoped>
.selected-buff-groups { container: buff-panel / inline-size; min-width: 0; color: var(--cx-letter); }
.buff-toolbar, .field-toggle, .field-stacks, .buff-filters, .buff-filters button, .selected-buff-trigger {
    display: flex;
    align-items: center;
    gap: 8px;
}
.buff-toolbar {
    flex-wrap: wrap;
    gap: 10px 22px;
    padding: 12px 14px;
    background: var(--cx-step);
    border-radius: 10px;
    font-size: 13px;
}
.character-controls { margin-top: 12px; }
.field-toggle { font-weight: 600; cursor: pointer; }
.field-stacks { color: var(--cx-dim); }
.shared-moonlight { min-width: 184px; padding-block: 0; }
.add-buff { margin-inline-start: auto; }
.buff-filters {
    overflow-x: auto;
    padding: 12px 0;
    scrollbar-width: thin;
    gap: 4px;
}
.buff-filters button, .selected-buff-trigger {
    color: var(--cx-letter);
    font: inherit;
    border: 0;
    background: transparent;
    cursor: pointer;
}
.buff-filters button {
    flex: none;
    padding: 7px 12px;
    font-size: 14px;
    border-radius: 8px;
    color: var(--cx-dim);
}
.buff-filters button:hover { background: var(--cx-step); }
.buff-filters button[aria-pressed="true"] { background: var(--cx-picked); color: var(--cx-letter); font-weight: 650; }
.buff-filters span { font-size: 12px; font-variant-numeric: tabular-nums; }
.buff-filters button[aria-pressed="true"] span { color: var(--cx-gold); }
.buff-empty { text-align: center; padding: 28px 0; color: var(--cx-dim); }
.buff-sources { column-gap: 16px; }
.buff-source {
    break-inside: avoid;
    margin-bottom: 14px;
    border-radius: 12px;
    border: 1px solid var(--cx-step-2);
    overflow: clip;
}
.selected-buff-trigger {
    width: 100%;
    min-height: 48px;
    padding: 6px 14px;
    text-align: start;
    background: var(--cx-step);
    font-size: 15px;
}
.selected-buff-trigger img { width: 34px; height: 34px; object-fit: contain; }
.selected-buff-trigger span { margin-inline-start: auto; font-size: 12px; color: var(--cx-dim); white-space: nowrap; }
.selected-buff-chevron { flex: none; margin-inline-start: 4px; color: var(--cx-dim); }
.selected-buff-trigger:hover .selected-buff-chevron { color: var(--cx-gold); }
.selected-buff-trigger[data-state="open"] .selected-buff-chevron { transform: rotate(180deg); }
.selected-buff-trigger:focus-visible, .buff-filters button:focus-visible { outline: 2px solid var(--cx-gold); outline-offset: -2px; }
.buff-entry { margin-inline: 14px; padding-block: 8px; }
.buff-entry + .buff-entry { border-top: 1px solid var(--cx-step-2); }
@container buff-panel (min-width: 900px) {
    .buff-sources.paired { column-count: 2; }
}
@container buff-panel (max-width: 620px) {
    .buff-toolbar { display: grid; grid-template-columns: 1fr auto; padding: 10px; gap: 8px; }
    .add-buff { grid-area: 1 / 2; }
    .field-stacks, .shared-moonlight { grid-column: 1 / -1; justify-content: space-between; }
    .buff-filters button { padding: 9px 6px; gap: 4px; font-size: 13px; }
    .buff-entry { margin-inline: 10px; }
    .selected-buff-trigger { padding-inline: 10px; }
}
</style>
