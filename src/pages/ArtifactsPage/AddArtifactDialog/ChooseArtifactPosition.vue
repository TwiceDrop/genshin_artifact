<template>
    <div class="choose-artifact-position" role="group" :aria-label="t('misc.artSlot')">
        <UiButton
            v-for="position in availablePositions"
            :key="position"
            :aria-pressed="position === props.modelValue"
            :aria-label="t('misc', position)"
            :title="ta(selectedArtData[position].text)"
            class="position-card"
            @click="emits('update:modelValue', position)"
        >
            <img :src="selectedArtData[position].url" alt="" />
            <span>{{ t('misc', position) }}</span>
        </UiButton>
    </div>
</template>

<script setup lang="ts">
import UiButton from '@/components/ui/UiButton.vue'
import { computed, watch } from "vue"

import { artifactsData } from "../../../assets/artifacts"
import type {ArtifactPosition, ArtifactSetName} from "@/types/artifact"
import { positions } from "@/constants/artifact"
import {useI18n} from "@/i18n/i18n"


const { t, ta } = useI18n()


interface Props {
    modelValue: ArtifactPosition,
    setName: ArtifactSetName
}

const props = withDefaults(defineProps<Props>(), {
    modelValue: "flower",
    setName: "archaicPetra"
})

interface Emits {
    (e: "update:modelValue", v: ArtifactPosition): void
}

const emits = defineEmits<Emits>()

const selectedArtData = computed(() => {
    return (artifactsData as any)[props.setName]
})

const availablePositions = computed((): ArtifactPosition[] => {
    return positions.filter(value => {
        return Object.prototype.hasOwnProperty.call(selectedArtData.value, value)
    })
})

watch(() => props.setName, () => {
    if (availablePositions.value.indexOf(props.modelValue) === -1) {
        const autoSelectedPosition = availablePositions.value[0]
        emits("update:modelValue", autoSelectedPosition)
    }
})
</script>

<style scoped>
.choose-artifact-position {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
}
.position-card {
    position: relative;
    min-width: 0;
    min-height: 74px;
    flex-direction: column;
    gap: 4px;
    padding: 6px 3px;
    background: var(--cx-step);
    color: var(--cx-dim);
}
.position-card:hover { border-color: var(--cx-gold); }
.position-card[aria-pressed="true"] {
    border-color: var(--cx-gold);
    background: color-mix(in srgb, var(--cx-gold) 12%, var(--cx-step-2));
    color: var(--cx-letter);
}
.position-card[aria-pressed="true"]::after {
    position: absolute;
    inset: auto 24% 0;
    height: 2px;
    border-radius: 2px 2px 0 0;
    background: var(--cx-gold);
    content: "";
}
.position-card span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
}
.position-card img { width: 36px; height: 36px; object-fit: contain; }
@media (max-width: 767px) {
    .choose-artifact-position { gap: 6px; }
    .position-card { min-height: 56px; }
    .position-card img { width: 28px; height: 28px; }
}
</style>
