<template>
    <div class="sub-stat-grid">
        <div v-for="(row, index) in modelValue" :key="index" class="sub-stat-card">
            <div class="stat-input">
                <ArtifactStatField :model-value="row?.value ?? ''" :label="t('misc.subStat')" :disabled="!row"
                    :invalid="analysis.invalidRows.includes(index)"
                    :percentage="row ? artifactTags[row.name].percentage : false"
                    @focusout="normalizeValue(index, $event)"
                    @update:model-value="updateValue(index, $event)">
                    <UiSelect :model-value="row?.name" :label="t('misc.subStat')" :options="tagOptions"
                        :placeholder="t('artPage.selectSubstat')"
                        @update:model-value="replaceRow(index, { name: $event as ArtifactSubStatName, value: row?.value ?? '' })" />
                </ArtifactStatField>
                <UiButton size="small" class="del-button" :disabled="!row" :aria-label="t('misc.del')" @click="replaceRow(index, null)">
                    <IconEpDelete aria-hidden="true" />
                </UiButton>
            </div>
            <template v-if="row">
                <div class="roll-caption">
                    <span v-if="analysis.invalidRows.includes(index)" class="invalid-note">{{ t('artPage.badRollValue') }}</span>
                    <span v-else class="line-summary">
                        {{ t('artPage.rollsOnLine').replace('{count}', rowRanges[index].rolls) }}
                        · {{ t('artPage.rollTier') }} {{ rowRanges[index].tier }}
                        <span v-if="rowRanges[index].upgrades !== '0'"> · {{ t('misc.rollCount') }} +{{ rowRanges[index].upgrades }}</span>
                    </span>
                    <UiButton size="small" class="roll-disclosure" :aria-expanded="expanded === index"
                        :aria-controls="'artifact-rolls-' + index" @click="expanded = expanded === index ? null : index">
                        {{ t('artPage.rollTier') }}
                    </UiButton>
                </div>
                <div :id="'artifact-rolls-' + index" class="roll-actions" :class="{ 'roll-actions-open': expanded === index }">
                    <div v-for="action in actions" :key="action.change" class="roll-action" :data-change="action.change">
                        <span>{{ t(action.label) }}</span>
                        <div class="tier-buttons">
                            <UiButton v-for="(tier, tierIndex) in rowTiers[index]" :key="tierIndex" size="small"
                                :disabled="!moves[index][action.key][tierIndex].length"
                                :aria-label="t(action.label) + ' ' + t('stat', row.name) + ' ' + tier"
                                :title="t('artPage.rollTier') + ' ' + tierIndex"
                                @click="applyMove(index, moves[index][action.key][tierIndex])">
                                {{ action.sign }}{{ tier }}
                            </UiButton>
                        </div>
                    </div>
                    <div v-if="pending?.index === index" class="roll-outcomes" role="group" :aria-label="t('misc.subStat')">
                        <UiButton v-for="result in pending.results" :key="result.value" size="small" @click="commitMove(index, result)">
                            {{ formatMoveValue(row.name, result.value) }}
                        </UiButton>
                    </div>
                </div>
            </template>
        </div>
    </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import ArtifactStatField from '@/components/input/ArtifactStatField.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import { artifactTags, subStats } from '@/constants/artifact'
import { tiersByStar } from '@/algorithms/artifact-roll-tiers.mjs'
import { analyzeArtifactSubstats, artifactRollValue, changeArtifactRoll } from '@/algorithms/artifact-substat-rolls.mjs'
import { convertDisplayTagValue } from '@/utils/utils'
import type { ArtifactSubStatName } from '@/types/artifact'
import { useI18n } from '@/i18n/i18n'
import IconEpDelete from '~icons/ep/delete'
import { knownBaseTier, readSubstatDraft, substatDraft, type SubstatDraft } from './substat-draft'

type Entry = SubstatDraft | null
type Move = ReturnType<typeof changeArtifactRoll>[number]
const props = defineProps<{
    modelValue: Entry[]
    star: number
    analysis: ReturnType<typeof analyzeArtifactSubstats>
}>()
const emit = defineEmits<{ (event: 'update:modelValue', value: Entry[]): void }>()
const { t } = useI18n()

const actions = [
    { change: 1, key: 'add', sign: '+', label: 'artPage.addRoll' },
    { change: -1, key: 'remove', sign: '−', label: 'artPage.removeRoll' },
] as const
const tagOptions = computed(() => subStats.map(value => ({ value, label: t('stat', value) })))
const expanded = ref<number | null>(null)
const pending = ref<{ index: number; results: Move[] } | null>(null)
watch(() => props.analysis, () => { pending.value = null })

const rowTiers = computed(() => props.modelValue.map(row => {
    if (!row) return []
    const { key } = readSubstatDraft(row)
    const suffix = artifactTags[row.name].percentage ? '%' : ''
    const labels = tiersByStar[props.star][key].map((_, tier) =>
        convertDisplayTagValue(row.name, artifactRollValue(props.star, key, [tier])) + suffix)
    return labels.map((label, i) => labels.indexOf(label) === labels.lastIndexOf(label) ? label : label + ' · ' + i)
}))

function normalizeValue(index: number, event: FocusEvent) {
    if (!(event.target instanceof HTMLInputElement)) return
    const row = props.modelValue[index]
    const history = props.analysis.candidates[index][0]
    if (!row || row.histories || !history?.length) return
    const { key } = readSubstatDraft(row)
    const value = String(convertDisplayTagValue(row.name, artifactRollValue(props.star, key, history)))
    if (value !== row.value) replaceRow(index, { ...row, value, enteredValue: row.enteredValue ?? row.value })
}

function showRange(values: number[]) {
    if (!values.length) return '—'
    const min = Math.min(...values), max = Math.max(...values)
    return min === max ? String(min) : min + '–' + max
}

const rowRanges = computed(() => props.analysis.candidates.map(histories => ({
    rolls: showRange(histories.map(history => history.length)),
    upgrades: showRange(histories.map(history => Math.max(0, history.length - 1))),
    tier: showRange(histories.map(history => history.reduce((sum, tier) => sum + tier, 0))),
})))

const moves = computed(() => props.modelValue.map((row, index) => {
    if (!row) return { add: [], remove: [] }
    const { key } = readSubstatDraft(row)
    const remaining = props.analysis.additionLimits[index]
    const histories = props.analysis.candidates[index]
    const tiers = tiersByStar[props.star][key]
    return {
        add: tiers.map((_, tier) => changeArtifactRoll(props.star, key, histories, tier, 1, remaining)),
        remove: tiers.map((_, tier) => changeArtifactRoll(props.star, key, histories, tier, -1, remaining)),
    }
}))

function replaceRow(index: number, row: Entry) {
    const next = [...props.modelValue]
    next[index] = row
    emit('update:modelValue', next)
}

function updateValue(index: number, value: string) {
    const row = props.modelValue[index]
    if (row) replaceRow(index, { name: row.name, value })
}

function commitMove(index: number, move: Move) {
    const row = props.modelValue[index]!
    const previous = row.baseTier ?? knownBaseTier(props.analysis.candidates[index])
    const baseTier = previous !== undefined && move.histories.every(history => history.includes(previous))
        ? previous : knownBaseTier(move.histories)
    replaceRow(index, substatDraft(row.name, move.value, move.histories, baseTier))
}

function formatMoveValue(name: ArtifactSubStatName, value: number) {
    return convertDisplayTagValue(name, value) + (artifactTags[name].percentage ? '%' : '')
}

function applyMove(index: number, results: Move[]) {
    if (results.length === 1) {
        commitMove(index, results[0])
        return
    }
    pending.value = { index, results }
}
</script>

<style scoped>
.sub-stat-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
.sub-stat-card {
    min-width: 0;
    padding: 6px;
    border: 1px solid var(--cx-step-2);
    border-radius: 9px;
    background: var(--cx-card);
}
.stat-input { display: flex; align-items: center; gap: 4px; }
.del-button { min-width: 26px; padding: 0; }
.roll-caption { display: flex; align-items: center; justify-content: space-between; gap: 4px; margin-top: 6px; }
.line-summary { font-size: 11px; line-height: 1.4; color: var(--cx-dim); font-variant-numeric: tabular-nums; }
.invalid-note { font-size: 12px; color: var(--cx-up); }
.roll-disclosure { display: none; }
.roll-actions { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; margin-top: 6px; }
.roll-outcomes { grid-column: 1 / -1; display: flex; flex-wrap: wrap; gap: 5px; }
.roll-action { display: grid; gap: 3px; font-size: 11px; --roll-action-ink: var(--cx-down); }
.roll-action[data-change="-1"] { --roll-action-ink: var(--cx-up); }
.roll-action > span { color: var(--roll-action-ink); }
.tier-buttons { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 3px; }
.tier-buttons [data-slot="button"] {
    padding: 2px 1px;
    min-width: 0;
    min-height: 26px;
    font-size: 10px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    color: var(--roll-action-ink);
    background: color-mix(in srgb, var(--roll-action-ink) 10%, var(--cx-card));
}
.tier-buttons [data-slot="button"]:hover:enabled { border-color: var(--roll-action-ink); }
@media (min-width: 1160px) {
    .tier-buttons { grid-template-columns: repeat(4, minmax(0, 1fr)); }
    .tier-buttons [data-slot="button"] { font-size: 11px; }
}
@media (max-width: 767px) {
    .sub-stat-grid { grid-template-columns: minmax(0, 1fr); gap: 8px; }
    .roll-disclosure { display: inline-flex; }
    .roll-actions { grid-template-columns: minmax(0, 1fr); }
    .roll-actions:not(.roll-actions-open) { display: none; }
    .tier-buttons { grid-template-columns: repeat(4, minmax(0, 1fr)); }
    .tier-buttons [data-slot="button"] { min-height: 36px; font-size: 12px; }
    .roll-outcomes [data-slot="button"] { min-height: 36px; }
}
</style>
