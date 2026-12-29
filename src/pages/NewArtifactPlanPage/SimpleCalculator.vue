<script setup>
import { useI18n } from '@/i18n/i18n'
import { panelLabels } from '@/algorithms/simple-calculation.mjs'
import characters from '@/assets/_gen_character'
import UiButton from '@/components/ui/UiButton.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'
import SimpleMember from './SimpleMember.vue'
import SimpleComparison from './SimpleComparison.vue'
import { useSimpleCalculation } from './useSimpleCalculation'

const props = defineProps({ gameEquipment: Function, reservedPieces: Function })
const emit = defineEmits(['professional', 'running'])
const { ta } = useI18n()
const { slots, members, scene, team, busy, progress, result, error, run, cancel,
    missing, hasFields, questions, answersOpen, output } = useSimpleCalculation(props, emit, ta)
function updateValue(input, member, field) {
    member.values[field] = input.validity.valid && input.value !== '' ? input.valueAsNumber : null
}
function openProfessional(equipment) {
    const { preset, simpleTeamArtifactIds } = result.value
    // The history keeps the original baseline. Only the working copy takes the displayed build.
    emit('professional', { ...preset, artifactIds: equipment.map(piece => piece.id) }, equipment, simpleTeamArtifactIds)
}
</script>

<template>
    <section class="simple-calculator">
        <header><h2>编队与穿戴</h2><span>{{ members.filter(m => m.name).length }} / 4</span></header>
        <div class="party">
            <SimpleMember v-for="(member, index) in members" :key="index" :member="member" :index="index"
                :taken="members.map(m => m.name)" :disabled="busy" @change="slots[index] = $event" />
        </div>
        <section v-if="scene && hasFields" ref="questions" class="questions">
            <header><h2>队友面板</h2>
                <UiButton :aria-expanded="answersOpen" :disabled="busy" @click="answersOpen = !answersOpen">{{ answersOpen ? '收起' : '修改面板' }}</UiButton>
            </header>
            <div v-if="answersOpen" class="answers">
                <div v-for="member in team.filter(m => m.fields.length)" :key="member.name" class="answer">
                    <strong>{{ ta(characters[member.name].nameLocale) }}</strong>
                    <div v-for="field in member.fields" :key="field" class="answer-field">
                        <div>
                            <label :for="member.name + field">{{ panelLabels[field] }}</label>
                            <UiButton v-if="member.initial[field] != null && member.values[field] !== member.initial[field]"
                                size="small" :disabled="busy" @click="member.values[field] = member.initial[field]">恢复预设值</UiButton>
                        </div>
                        <UiNumberInput :id="member.name + field" v-model="member.values[field]" :disabled="busy"
                            @input="updateValue($event.target, member, field)" :aria-invalid="member.values[field] == null"
                            :aria-label="ta(characters[member.name].nameLocale) + ' · ' + panelLabels[field]" :min="0" step="any" allow-empty />
                    </div>
                </div>
            </div>
            <p v-if="team.some(m => m.preset && m.override && m.fields.some(key => m.values[key] == null))" role="status">请填写换套后的面板</p>
        </section>
        <div class="actions">
            <span v-if="error" role="alert">{{ error }}</span>
            <span v-if="busy" role="status">计算中 {{ progress == null ? '' : progress.toFixed(1) + '%' }}</span>
            <UiButton v-if="busy" @click="cancel">取消计算</UiButton>
            <UiButton v-else class="run" variant="primary" :disabled="missing || !slots[0].name" @click="run">
                <span aria-hidden="true">✦</span>{{ result ? '重新计算' : '开始计算' }}
            </UiButton>
        </div>
        <div v-if="result" ref="output" class="output">
            <SimpleComparison :result="result" :scene="scene" :team="team" :busy="busy"
                @professional="openProfessional" />
        </div>
    </section>
</template>

<style scoped>
.simple-calculator { display:grid; gap:16px; grid-template-columns:minmax(0,1fr); padding-bottom:32px; font-variant-numeric:tabular-nums; }
header,.actions,.answer-field > div { display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap; }
header span,.actions span { color:var(--cx-dim); font-size:14px; }
h2 { margin:0; font-size:17px; }
.party,.answers { display:grid; grid-template-columns:1.15fr repeat(3,minmax(0,1fr)); gap:14px; }
.actions { justify-content:flex-end; }
.actions [role=alert] { margin-right:auto; overflow-wrap:anywhere; color:var(--cx-up); }
.actions .run { min-width:170px; min-height:42px; border-radius:22px; font-size:15px; }
.run span { color:inherit; }
.questions,.output { scroll-margin-block:132px 36px; }
.questions { padding:18px; border-radius:var(--cx-radius); background:var(--cx-card); display:grid; gap:12px; }
.answers { grid-template-columns:repeat(auto-fit,minmax(min(100%,300px),1fr)); }
.answer { display:grid; gap:8px; padding:14px; background:var(--cx-step); border-radius:12px; }
.answer-field { display:grid; grid-template-columns:1fr minmax(0,130px); align-items:center; gap:10px; font-size:14px; }
.answer :deep(input) { width:130px; min-height:40px; text-align:right; }
.answer :deep([aria-invalid=true]) { border-color:var(--cx-up); }
.questions p { color:var(--cx-up); font-size:14px; }
@container single-calculator (max-width:1100px) { .party { grid-template-columns:repeat(2,minmax(0,1fr)); } }
@container single-calculator (max-width:820px) {
    .party,.answers { grid-template-columns:minmax(0,1fr); gap:10px; }
    .actions .run { width:100%; }
    .questions { padding:12px; }
}
</style>
