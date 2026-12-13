<template>
    <div class="character-filters" :class="{ 'with-filter': $slots.searchFilter }">
        <CharacterElementFilter :model-value="element" @update:model-value="setElement" />
        <UiInput :model-value="search" @update:model-value="search = $event.trim()" class="character-search"
            type="search" placeholder="搜索角色" aria-label="搜索角色" />
        <slot name="searchFilter" />
    </div>
    <CharacterResultsTransition>
        <div v-if="visibleOptions.length" :key="element" class="character-options">
            <UiButton v-for="option in visibleOptions" :key="option.value" class="character-choice"
                :disabled="added?.has(option.value)" :aria-pressed="typeof selected === 'string' ? option.value === selected : selected?.has(option.value)"
                @click="emit('select', option.value)">
                <span class="character-thumb" aria-hidden="true" :data-rarity="option.star">
                    <img :src="option.avatar" alt="" loading="lazy" />
                </span>
                <span>{{ option.label }}</span>
                <small v-if="added?.has(option.value)">已添加</small>
            </UiButton>
        </div>
        <p v-else :key="'empty-' + element" role="status">暂无结果</p>
    </CharacterResultsTransition>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import CharacterElementFilter from './CharacterElementFilter.vue'
import CharacterResultsTransition from './CharacterResultsTransition.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'

export interface CharacterOption {
    value: string
    label: string
    avatar: string
    element: string
    star: number
}

const props = defineProps<{
    options: CharacterOption[]
    selected?: string | ReadonlySet<string>
    added?: ReadonlySet<string>
    animateHeightChange: (update: () => void) => Promise<void>
}>()
const emit = defineEmits<{ (event: 'select', value: string): void }>()

const search = ref('')
const element = ref('all')
const visibleOptions = computed(() => {
    const query = search.value.toLowerCase()
    return props.options.filter(option => (element.value === 'all' || option.element === element.value)
        && option.label.toLowerCase().includes(query))
        .sort((a, b) => b.star - a.star)
})

function setElement(value: string) {
    if (value === element.value) return
    void props.animateHeightChange(() => { element.value = value })
}
</script>

<style scoped>
.character-filters { display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; }
.character-filters.with-filter { grid-template-columns: minmax(0, 1fr) auto; align-items: center; }
.character-filters.with-filter .character-element-tabs { grid-column: 1 / -1; }
.character-search { width: 100%; box-sizing: border-box; padding: 10px 12px; border: 1px solid var(--cx-step-2); border-radius: 9px; background: var(--cx-step); color: var(--cx-letter); font: inherit; }
.character-options { display: grid; grid-template-columns: repeat(auto-fill, minmax(84px, 1fr)); gap: 6px; margin-top: 12px; }
.character-choice { display: grid; align-content: start; justify-content: stretch; justify-items: center; gap: 4px; min-width: 0; padding: 6px 3px; border: 1px solid transparent; border-radius: 10px; background: transparent; color: var(--cx-letter); font: inherit; font-size: 12px; overflow-wrap: anywhere; }
.character-choice:hover:enabled { background: var(--cx-step); border-color: var(--cx-step-2); }
.character-choice[aria-pressed="true"] { background: var(--cx-step); border-color: var(--cx-gold); }
.character-choice:disabled .character-thumb { filter: grayscale(1); }
.character-choice:focus-visible, .character-search:focus-visible { outline: 2px solid var(--cx-gold); }
.character-thumb { width: 62px; height: 62px; overflow: hidden; border-radius: 9px; }
.character-thumb[data-rarity="5"] { background: linear-gradient(145deg, #76513e, #c69960); }
.character-thumb[data-rarity="4"] { background: linear-gradient(145deg, #554c72, #9886b2); }
.character-thumb img { display: block; width: 100%; height: 100%; object-fit: cover; }
</style>
