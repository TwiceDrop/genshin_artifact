<template>
    <div ref="gear" class="gear">
        <template v-for="(slot, index) in slots" :key="slot.position">
            <ArtifactDisplay v-if="slot.item" :item="slot.item" :character-name="entry.characterName"
                :buttons="false" two-column short-recharge role="button" aria-haspopup="dialog"
                :selectable="!disabled" :aria-disabled="disabled"
                :aria-label="entry.label + ' · ' + t('misc', slot.position) + ' · ' + ta(artifacts[slot.item.setName][slot.position].text) + ' +' + slot.item.level"
                @click="openSlot(index)" />
            <UiButton v-else class="empty-piece" variant="outline" :disabled="disabled" aria-haspopup="dialog"
                :aria-label="entry.label + ' · ' + t('misc', slot.position)" @click="openSlot(index)">
                <span aria-hidden="true">＋</span>{{ t('misc', slot.position) }}
            </UiButton>
        </template>
        <RosterArtifactPicker v-if="picking !== null" v-model="open" :entry="entry" :roster="roster"
            :position="slots[picking].position" :slots="slots" :team-equipment="true" :available-set="availableSet"
            :highlight-tags="characterArtifactHighlights(entry.characterName)" :piece-icon="pieceIcon"
            :return-focus="focusSlot" @equip="emit('equip', picking, $event)" />
    </div>
</template>

<script setup>
import { computed, ref, onDeactivated } from 'vue'
import ArtifactDisplay from '@/components/display/ArtifactDisplay.vue'
import RosterArtifactPicker from '@/components/import/RosterArtifactPicker.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { characterArtifactHighlights } from '@/utils/character-artifact-highlights'
import { POSITIONS } from '@/import/miyoushe.mjs'
import { useI18n } from '@/i18n/i18n'
import artifacts from '@/assets/_gen_artifact'

const props = defineProps(['entry', 'roster', 'items', 'disabled', 'availableSet'])
const emit = defineEmits(['equip'])
const { t, ta } = useI18n()
const gear = ref(null), open = ref(false), picking = ref(null)
const slots = computed(() => POSITIONS.map((position, index) => ({
    position, item: props.items.get(props.entry.artifactIds[index]),
})))
const pieceIcon = item => artifacts[item.setName][item.position]?.url
function openSlot(index) {
    picking.value = index
    open.value = true
}
function focusSlot() {
    gear.value?.children[picking.value]?.focus({ preventScroll: true })
}
onDeactivated(() => { open.value = false })
</script>

<style scoped>
.gear > [role="button"]:focus-visible { outline: 2px solid var(--cx-gold); outline-offset: 2px; }
.gear > [role="button"].selectable:hover { box-shadow: inset 0 0 0 1px var(--cx-gold); }
.gear > .empty-piece { height: 100%; min-height: 88px; border-style: dashed; color: var(--cx-dim); }
</style>
