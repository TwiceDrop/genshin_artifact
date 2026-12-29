<template>
    <ArtifactPromptDialog ref="prompt" />
    <UiDialog :title="t(initial ? 'artPage.edit' : 'artPage.newArt')" :model-value="props.modelValue" :return-focus="returnFocus"
        content-class="artifact-add-dialog" :width="geSmall ? '1120px' : '520px'"
        :max-width="geSmall ? 'calc(100vw - 32px)' : 'calc(100vw - 20px)'"
        :max-height="geSmall ? 'min(90dvh, 740px)' : '90dvh'"
        @escape-key-down="confirmBack"
        @update:model-value="emits('update:modelValue', $event)">
        <div class="add-fields">
            <div class="add-preview">
                <ArtifactIcon :item="{ setName, position, star, level }" :size="geSmall ? 56 : 42" />
                <div class="add-preview-label">
                    <strong>{{ ta(artifactData.nameLocale) }}</strong>
                    <span>{{ t('misc', position) }}</span>
                </div>
            </div>
            <div class="add-set">
                <h3 class="item-title">{{ t('misc.artSet') }}</h3>
                <SelectArtifactSet shadcn :model-value="setName" :placeholder="t('misc.artSet')"
                    @update:model-value="handleSetNameChange($event as ArtifactSetName)" />
            </div>
            <div class="add-positions">
                <h3 class="item-title">{{ t('misc.artSlot') }}</h3>
                <ChooseArtifactPosition v-model="position" :set-name="setName" />
            </div>
            <div class="add-quality">
                <h3 class="item-title">{{ t('misc.quality') }}</h3>
                <ArtifactStarField :model-value="star" :min="artifactData.minStar" :max="artifactData.maxStar"
                    @update:model-value="handleStarChange" />
            </div>
            <div class="add-level">
                <h3 class="item-title">{{ t('misc.lvl') }}</h3>
                <ArtifactLevelField v-model="level" :max="artifactLevelCaps[star]" slider />
            </div>
            <div ref="mainStatSection" class="add-main-stat">
                <h3 class="item-title">{{ t('misc.mainStat') }}</h3>
                <SelectArtifactMainTag v-model="mainTag" :position="position" :invalid="validationRequested && !mainStatValid" />
                <UiAlert v-if="validationRequested && !mainStatValid" tone="error">
                    {{ t('artPage.badMainValue').replace('{max}', mainStatLimit + (artifactTags[mainTag.name].percentage ? '%' : '')) }}
                </UiAlert>
            </div>
            <div ref="substatSection" class="add-sub-stats">
                <div class="sub-stat-heading">
                    <h3 class="item-title">{{ t('misc.subStat') }}</h3>
                    <div class="sub-stat-random">
                        <UiButton size="small" @click="shuffleInitialSubstats">{{ t('artPage.randomSubstats') }}</UiButton>
                        <UiButton size="small" :disabled="!countShuffleBudgets.length" @click="shuffleSubstatUpgrades">
                            {{ t('artPage.randomRolls') }}
                        </UiButton>
                    </div>
                </div>
                <div class="sub-stat-total">
                    {{ t('artPage.totalRolls') }} <strong>{{ rollCount }}</strong> / {{ showRange(analysis.budgets) }}
                </div>
                <div class="sub-stat-progress" :class="{ 'sub-stat-complete': analysis.valid }" role="progressbar"
                    :aria-label="t('artPage.totalRolls')" aria-valuemax="100" :aria-valuenow="Math.round(progress)">
                    <div :style="{ width: progress + '%' }" />
                </div>
                <UiAlert v-if="analysis.conflict" tone="error">{{ t('artPage.conflictingSubstats') }}</UiAlert>
                <UiAlert v-else-if="validationRequested && !analysis.valid && !analysis.invalidRows.length" tone="error">
                    {{ validationMessage }}
                </UiAlert>
                <SelectArtifactNormalTag v-model="normalTags" :star="star" :analysis="analysis" />
            </div>
        </div>

        <template #footer>
            <div class="add-actions">
                <div class="add-submit">
                    <UiButton @click="emits('update:modelValue', false)">{{ t('misc.cancel') }}</UiButton>
                    <UiButton variant="primary" @click="onConfirm">{{ t('misc.confirm') }}</UiButton>
                </div>
            </div>
        </template>
    </UiDialog>
</template>

<script setup lang="ts">
import { computed, nextTick, ref, watch, type Ref } from 'vue'
import { artifactMainValue } from '@/import/good'
import { mainStatWithinLimit, warehouseArtifactEdit } from '@/import/warehouse-edits.mjs'
import ArtifactIcon from '@/components/display/ArtifactIcon.vue'
import { useScreen } from '@/composables/screen'
import { isNative } from '@/platform/native.mjs'
import UiAlert from '@/components/ui/UiAlert.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import ArtifactStarField from '../ArtifactStarField.vue'
import ArtifactLevelField from '../ArtifactLevelField.vue'
import ArtifactPromptDialog from '../ArtifactPromptDialog.vue'

import ChooseArtifactPosition from "./ChooseArtifactPosition"
import SelectArtifactNormalTag from "./SelectArtifactNormalTag"
import SelectArtifactMainTag from "./SelectArtifactMainTag"
import SelectArtifactSet from "@c/select/SelectArtifactSet"

import { getArtifactRealValue } from "@util/utils"
import { randomInitialSubstats, randomSubstatUpgrades } from '@/artifacts_numeric/random_normal_tag'
import { convertDisplayTagValue } from '@util/utils'
import { artifactsData } from "@asset/artifacts"
import { artifactTags } from "@const/artifact"
import type {ArtifactPosition, ArtifactSetName, ArtifactStatName, IArtifact, IArtifactContentOnly, IArtifactTag} from "@/types/artifact"
import { isArtifactExists } from "@/utils/artifacts"
import { convertArtifactStatName } from '@/utils/converter'
import { randomElement } from '@/utils/random'
import { analyzeArtifactSubstats, artifactLevelCaps } from '@/algorithms/artifact-substat-rolls.mjs'
import { displayValue } from '@/algorithms/artifact-score/rules.mjs'
import { knownBaseTier, readSubstatDraft, substatDraft, type SubstatDraft } from './substat-draft'

import {useI18n} from "@/i18n/i18n";

const prompt = ref<InstanceType<typeof ArtifactPromptDialog> | null>(null)

const { t, ta } = useI18n()
const { geSmall } = useScreen()


interface Props {
    modelValue: boolean
    initial?: IArtifact
    returnFocus?: () => void
}

const props = withDefaults(defineProps<Props>(), {
    modelValue: false
})


interface Emits {
    (e: "update:modelValue", v: boolean): void,
    (e: "discard"): void,
    (e: "confirm", v: IArtifactContentOnly): void
}
const emits = defineEmits<Emits>()

// The edit dialog mounts once per edit. Keep its draft separate from the warehouse and the add dialog.
const initial = props.initial
const setName: Ref<ArtifactSetName> = ref(initial?.setName ?? "archaicPetra")
const position: Ref<ArtifactPosition> = ref(initial?.position ?? "flower")

interface IArtifactTagString {
    name: ArtifactStatName,
    value: string
}

function enteredValue({ name, value }: IArtifactTag) {
    return String(artifactTags[name].percentage ? value * 100 : value)
}

const star = ref(initial?.star ?? 5)
const level = ref(initial?.level ?? 20)
// Keep the exact imported or table value while the displayed text is untouched.
let main: IArtifactTag = initial?.mainTag ?? {
    name: 'lifeStatic', value: artifactMainValue('lifeStatic', star.value, level.value)
}
const mainTag: Ref<IArtifactTagString> = ref({
    name: main.name, value: String(convertDisplayTagValue(main.name, main.value))
})
watch([star, level, () => mainTag.value.name], ([quality, currentLevel, name]) => {
    main = { name, value: artifactMainValue(name, quality, currentLevel) }
    mainTag.value.value = String(convertDisplayTagValue(name, main.value))
})


const normalTags = ref<(SubstatDraft | null)[]>(Array.from({ length: 4 }, (_, index) => {
    const tag = initial?.normalTags[index]
    if (!tag) return null
    const { name, value } = tag
    const shown = displayValue(convertArtifactStatName(name), value)
    return {
        name, value: String(convertDisplayTagValue(name, shown)),
        enteredValue: enteredValue(tag),
    }
}))

function draftSnapshot() {
    return JSON.stringify([setName.value, position.value, star.value, level.value, mainTag.value, normalTags.value])
}
let openedDraft: string
watch(() => props.modelValue, open => {
    if (open) openedDraft = draftSnapshot()
}, { immediate: true })

async function confirmBack(event: KeyboardEvent) {
    if (!isNative || draftSnapshot() === openedDraft) return
    event.preventDefault()
    try {
        await prompt.value!.confirm('放弃未保存的修改吗？', t('misc.hint'), { type: 'warning' })
    } catch (reason) {
        if (reason === 'cancel' || reason === 'close') return
        throw reason
    }
    emits('update:modelValue', false)
    if (!initial) emits('discard')
}

const validationRequested = ref(false)
const mainStatSection = ref<HTMLElement | null>(null)
const mainStatLimit = computed(() => {
    const name = mainTag.value.name
    return convertDisplayTagValue(name, artifactMainValue(name, star.value, level.value))
})
const mainStatValid = computed(() => mainStatWithinLimit(mainTag.value.value, mainStatLimit.value))
const substatSection = ref<HTMLElement | null>(null)
const parsedSubstats = computed(() => normalTags.value.map(row => row && readSubstatDraft(row)))
const analysis = computed(() => analyzeArtifactSubstats(star.value, level.value,
    convertArtifactStatName(mainTag.value.name), parsedSubstats.value))
const maxRolls = computed(() => analysis.value.budgets.at(-1)!)
const rollCount = computed(() => analysis.value.totalRange ? showRange(analysis.value.totalRange) : '—')
const validationMessage = computed(() => {
    const { lineCount, lineRange } = analysis.value
    if (lineCount >= lineRange[0] && lineCount <= lineRange[1]) return t('artPage.badRollBudget')
    return t('artPage.badSubstatCount').replace('{count}', String(lineCount)).replace('{required}', showRange(lineRange))
})
const progress = computed(() => maxRolls.value
    ? Math.min(analysis.value.totalRange?.[1] ?? 0, maxRolls.value) * 100 / maxRolls.value : 100)
const selectedSubstats = computed(() => normalTags.value.flatMap(row => row ? [row.name] : []))
const initialSubstats = computed(() => normalTags.value.flatMap((row, index) => {
    if (!row) return []
    const baseTier = row.baseTier ?? knownBaseTier(analysis.value.candidates[index])
    return baseTier === undefined ? [] : [{ name: row.name, baseTier }]
}))
const countShuffleBudgets = computed(() => {
    const names = selectedSubstats.value
    if (!names.length || initialSubstats.value.length !== names.length || new Set(names).size !== names.length ||
        names.some(name => name === mainTag.value.name)) return []
    const budgets = analysis.value.budgets.filter(total => Math.min(4, total) === names.length)
    return budgets.some(total => total > names.length) ? budgets : []
})

const artifactData = computed((): any => {
    return artifactsData[setName.value];
})

function handleStarChange(e: number) {
    if (e >= artifactData.value.minStar && e <= artifactData.value.maxStar) {
        if (star.value !== e) {
            normalTags.value = normalTags.value.map(row => row && { name: row.name, value: row.value })
        }
        star.value = e;
        level.value = artifactLevelCaps[e];
    }
}

function handleSetNameChange(e: ArtifactSetName) {
    setName.value = e;
    handleStarChange(artifactData.value.maxStar);
}

function getArtifact(): IArtifactContentOnly {
    return {
        setName: setName.value,
        position: position.value,
        mainTag: getArtifactMainTag(),
        normalTags: getArtifactNormalTags(),
        star: star.value,
        level: level.value,
    }
}

function getArtifactMainTag(): IArtifactTag {
    if (mainTag.value.value === String(convertDisplayTagValue(main.name, main.value))) return { ...main }
    const { name, value } = mainTag.value
    return { name, value: getArtifactRealValue(name, Number(value)) }
}

function getArtifactNormalTags(): IArtifactTag[] {
    return normalTags.value.flatMap((row, index) => {
        const parsed = parsedSubstats.value[index]
        if (!row || !parsed || parsed.value === 0) return []
        // An untouched imported stat may carry more precision than the field displays.
        const original = initial?.normalTags[index]
        if (original?.name === row.name && row.enteredValue === enteredValue(original)) return [{ ...original }]
        return [{ name: row.name, value: displayValue(parsed.key, parsed.value) }]
    })
}

function showRange(values: number[]) {
    const lower = values[0], upper = values.at(-1)
    return lower === upper ? String(lower) : lower + '–' + upper
}

function shuffleInitialSubstats() {
    const lineCount = Math.min(4, randomElement(analysis.value.budgets))
    const drafts = randomInitialSubstats(star.value, lineCount, mainTag.value.name)
        .map(({ name, value, history, baseTier }) => substatDraft(name, value, [history], baseTier))
    normalTags.value = [...drafts, ...Array<null>(4 - drafts.length).fill(null)]
    validationRequested.value = false
}

function shuffleSubstatUpgrades() {
    const total = randomElement(countShuffleBudgets.value)
    const drafts = randomSubstatUpgrades(star.value, total, initialSubstats.value)
        .map(({ name, value, history, baseTier }) => substatDraft(name, value, [history], baseTier))
    normalTags.value = normalTags.value.map(row => row ? drafts.find(draft => draft.name === row.name)! : null)
    validationRequested.value = false
}

async function onConfirm() {
    validationRequested.value = true
    if (!mainStatValid.value) {
        await nextTick()
        mainStatSection.value?.scrollIntoView({ block: 'nearest' })
        return
    }
    if (!analysis.value.valid) {
        await nextTick()
        const firstInvalid = analysis.value.invalidRows[0]
        const section = substatSection.value
        const target = firstInvalid === undefined || analysis.value.conflict
            ? section : section?.querySelectorAll('.sub-stat-card')[firstInvalid]
        target?.scrollIntoView({ block: 'nearest' })
        return
    }
    validationRequested.value = false
    const result = getArtifact()

    if (!initial && isArtifactExists(result)) {
        prompt.value?.confirm(t('artPage.dup'), t('misc.hint'), {
            confirmButtonText: t('misc.cont'),
            cancelButtonText: t('misc.cancel'),
        }).then(() => emits('confirm', result), () => {})
    } else {
        emits('confirm', initial ? warehouseArtifactEdit(initial, result, analysis.value.totalRange!) : result)
    }
}


</script>

<style scoped>
:global(.artifact-add-dialog > header) {
    flex: none;
    border-bottom: 1px solid var(--cx-step-2);
}
:global(.artifact-add-dialog .ui-dialog-body) { padding: 16px 20px; }
:global(.ui-dialog.artifact-add-dialog > footer) {
    flex: none;
    padding: 12px 20px;
    border-top: 1px solid var(--cx-step-2);
}
.add-fields {
    display: grid;
    grid-template-columns: minmax(252px, 1fr) minmax(0, 2fr);
    grid-template-rows: repeat(4, max-content) 1fr;
    grid-template-areas: "preview positions"
                         "set stats"
                         "main stats"
                         "quality stats"
                         "level stats";
    align-items: start;
    gap: 12px 16px;
    font-size: 14px;
}
.add-fields > * { min-width: 0; }
.add-preview {
    grid-area: preview;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 12px;
    border: 1px solid color-mix(in srgb, var(--cx-gold) 30%, var(--cx-step-2));
    border-radius: 10px;
    background: var(--cx-step);
}
.add-preview-label { display: grid; gap: 4px; min-width: 0; }
.add-preview-label strong { overflow-wrap: anywhere; }
.add-preview-label span { color: var(--cx-dim); font-size: 12px; }
.add-set { grid-area: set; }
.add-positions { grid-area: positions; }
.add-main-stat { grid-area: main; --add-stat-width: 82px; }
.add-quality { grid-area: quality; }
.add-level { grid-area: level; }
.add-sub-stats {
    grid-area: stats;
    padding: 12px 14px;
    border: 1px solid var(--cx-step-2);
    border-radius: 10px;
    background: var(--cx-step);
    --add-stat-width: clamp(48px, 6.25vw, 66px);
}
.item-title { margin: 0 0 6px; color: var(--cx-dim); font-size: 13px; font-weight: 600; }
.add-positions .item-title, .add-sub-stats .item-title { color: var(--cx-letter); }
.sub-stat-heading { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
.sub-stat-heading .item-title { margin: 0; }
.sub-stat-random { display: flex; gap: 5px; flex-wrap: wrap; justify-content: flex-end; }
.sub-stat-total { margin-top: 8px; font-size: 12px; color: var(--cx-dim); font-variant-numeric: tabular-nums; }
.sub-stat-total strong { color: var(--cx-gold); font-size: 14px; }
.sub-stat-progress { height: 4px; margin: 7px 0 10px; overflow: hidden; border-radius: 3px; background: var(--cx-step-2); }
.sub-stat-progress > div { height: 100%; border-radius: inherit; background: var(--cx-gold); }
.sub-stat-complete > div { background: var(--cx-down); }
.add-sub-stats :deep(.ui-alert) { margin-bottom: 8px; }
.add-set :deep([role="combobox"]) { width: 100%; }
.add-fields :deep(.artifact-stat-field) { grid-template-columns: minmax(0, 1fr) var(--add-stat-width) auto; }
.add-sub-stats :deep(.artifact-stat-field [role="combobox"]) { gap: 6px; padding-inline: 8px; }
.add-fields :deep(.artifact-stat-field input) { padding-inline: 7px; text-align: end; }
.add-fields :deep(.stat-suffix) { padding-inline: 6px; }
.add-fields :deep(input) { font-variant-numeric: tabular-nums; }
.add-level :deep(.artifact-level) { gap: 12px; --slider-row-height: 36px; }
.add-level :deep(.level-stepper) { grid-template-columns: 30px minmax(36px, 48px) 30px; }
.add-actions { display: flex; justify-content: flex-end; }
.add-submit { display: flex; gap: 8px; }
.add-submit [data-variant="primary"] { min-width: 76px; }

@media (max-width: 767px) {
    :global(.artifact-add-dialog .ui-dialog-body) { padding: 12px 16px; }
    :global(.ui-dialog.artifact-add-dialog > footer) { padding: 12px 16px; }
    .add-fields {
        grid-template-columns: minmax(0, 1fr);
        grid-template-rows: none;
        grid-template-areas: "preview" "set" "positions" "quality" "level" "main" "stats";
    }
    .add-preview { padding: 8px 10px; }
    .add-main-stat, .add-sub-stats { --add-stat-width: 88px; }
    .add-sub-stats { padding: 10px 12px; }
    .add-fields :deep([data-slot="input"]),
    .add-fields :deep([data-slot="select-trigger"]),
    .add-fields :deep(.artifact-star),
    .add-level :deep([data-slot="button"]),
    .add-actions [data-slot="button"] { min-height: 36px; }
}
</style>
