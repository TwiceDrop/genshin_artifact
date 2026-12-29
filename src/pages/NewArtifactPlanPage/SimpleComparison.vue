<script setup>
import { computed, ref } from 'vue'
import { useI18n } from '@/i18n/i18n'
import { buffData } from '@buff'
import characters from '@/assets/_gen_character'
import { artifactsData } from '@/assets/artifacts'
import { convertArtifactNameBack } from '@/utils/converter'
import { DAMAGE_REACTION_LABELS } from '@/algorithms/reaction-labels.mjs'
import { panelLabels, improvement, simpleMinArtifactLevel } from '@/algorithms/simple-calculation.mjs'
import { presetSets } from '@/algorithms/artifact-set-summary.mjs'
import { buildIds } from '@/algorithms/calculation-history.mjs'
import { compareEquipment } from '@/composables/artifactComparison.mjs'
import UiButton from '@/components/ui/UiButton.vue'
import ArtifactDisplay from '@/components/display/ArtifactDisplay.vue'
import OptimizationResultsDialog from './OptimizationResultsDialog.vue'

const props = defineProps({ result: Object, scene: Object, team: Array, busy: Boolean })
defineEmits(['professional'])
const { ta, t } = useI18n()
const comparison = ref(false)
const selection = ref(0)
const score = computed(() => selection.value ? props.result.results[selection.value - 1].value : props.result.best)
const pieces = computed(() => selection.value
    ? buildIds(props.result.results[selection.value - 1]).map(id => props.result.items[id]) : props.result.pieces)
// A game snapshot and its edited inventory piece can still share an ID.
const changes = computed(() => compareEquipment(pieces.value, props.result.equipment))
const unchanged = computed(() => !changes.value.some(Boolean))
const change = computed(() => improvement(props.result.before, score.value))
const number = n => n.toLocaleString('zh-CN', { maximumFractionDigits: 2 })
const signed = n => (n > 0 ? '+' : '') + number(n)
const name = key => ta(characters[key].nameLocale)
const skill = computed(() => ta(props.scene.entry.title) + ' · ' + ta(props.scene.entry.text))
const reaction = computed(() => props.scene.entry.reaction === 'normal' ? '普通伤害' : DAMAGE_REACTION_LABELS[props.scene.entry.reaction])
const effects = list => list.map(key => ta(buffData[key].nameLocale)).join('、')
const setTitle = key => ta(artifactsData[key].nameLocale)
function setLabel(member) {
    if (member.override) return setTitle(convertArtifactNameBack(member.override))
    return presetSets(member.gear.map(piece => ({ setName: convertArtifactNameBack(piece.set_name) })), setTitle).label
}
const parameters = computed(() => {
    const { character, entry } = props.scene
    const meta = characters[character.name]
    const values = [...meta.config, ...meta.configSkill].map(field => {
        const value = entry.params[field.name] ?? character.params[character.name]?.[field.name]
        return ta(field.title) + ' ' + (typeof value === 'boolean' ? (value ? '开' : '关') : value)
    })
    if (props.scene.selfBuffs.length) values.push(effects(props.scene.selfBuffs.map(buff => buff.name)))
    return values.join(' · ')
})
</script>

<template>
    <section class="comparison">
        <header>
            <h2>{{ name(scene.character.name) }} · {{ skill }}</h2><strong class="tag">{{ reaction }}</strong>
            <UiButton :disabled="busy" @click="$emit('professional', pieces ?? result.equipment)">带入专业模式</UiButton>
        </header>
        <div class="metrics" aria-live="polite">
            <div>当前穿戴 · 期望伤害<b>{{ number(result.before) }}</b></div>
            <div>{{ selection ? '候选 ' + selection : '仓库最优' }} · 期望伤害<b class="best">{{ score == null ? '—' : number(score) }}</b></div>
            <strong v-if="score != null" class="gain" :class="{up:change.delta>0,down:change.delta<0}">
                {{ signed(change.delta) }} · {{ change.percent === null ? '—' : signed(change.percent) + '%' }}
            </strong>
        </div>
        <details>
            <summary>计算条件</summary>
            <dl>
                <dt>技能</dt><dd>{{ skill }} · {{ reaction }} {{ parameters }}</dd>
                <dt>敌人</dt><dd>Lv.{{ result.input.enemy.level }} · 全元素抗性 {{ number(result.input.enemy.pyro_res * 100) }}%</dd>
                <dt v-if="scene.resonance.length">元素共鸣</dt><dd v-if="scene.resonance.length">{{ effects(scene.resonance.map(b => b.name)) }}</dd>
                <template v-for="member in team" :key="member.name">
                    <dt>{{ name(member.name) }}</dt>
                    <dd>
                        <span v-if="member.override">模拟穿戴 · </span>{{ setLabel(member) }}
                        <span v-for="field in member.fields" :key="field"> · {{ panelLabels[field] }} {{ number(member.values[field]) }}（{{ member.initial[field] === member.values[field] ? '预设' : '手填' }}）</span>
                        <div>{{ effects(member.effects.map(e => e.id)) }}</div>
                    </dd>
                </template>
                <dt>配装</dt><dd>穿戴保护 · Lv.{{ simpleMinArtifactLevel }}+ · {{ result.preset.constraint.setNames.map(key => ta(artifactsData[key].nameLocale)).join('、') || '不限套装' }}</dd>
            </dl>
        </details>
        <template v-if="pieces">
            <header>
                <h3>配装结果</h3>
                <strong v-if="unchanged" class="tag">五件未变</strong>
                <UiButton v-if="selection" @click="selection = 0">仓库最优</UiButton>
                <UiButton @click="comparison = true">比较候选</UiButton>
            </header>
            <div v-if="!unchanged" class="pieces">
                <div v-for="(piece,i) in pieces" :key="piece.id" :class="{changed:!!changes[i]}">
                    <div class="slot">{{ t('misc',piece.position) }} · {{ changes[i] ? '更换' : '当前穿戴' }}</div>
                    <ArtifactDisplay shadcn :item="piece" :character-name="scene.character.name" />
                </div>
            </div>
            <OptimizationResultsDialog v-if="comparison" v-model="comparison" :results="result.results" :input="result.input"
                infusion="None" :get-artifact="id => result.items[id]" :selected-index="selection || 1"
                :skill-label="skill" :objective-label="reaction + ' · 期望伤害'" :objective-before="result.before" @select="selection = $event" />
        </template>
    </section>
</template>

<style scoped>
.comparison { display:grid; gap:18px; grid-template-columns:minmax(0,1fr); background:var(--cx-card); padding:22px; border-radius:var(--cx-radius); }
header,.metrics { display:flex; align-items:center; flex-wrap:wrap; gap:12px; }
h2,h3 { font-size:17px; margin:0; }
header button:first-of-type { margin-left:auto; }
.tag,.gain { background:var(--cx-step); padding:6px 12px; border-radius:16px; font-size:14px; }
.metrics { display:grid; grid-template-columns:minmax(0,1fr) minmax(0,1fr) auto; padding:16px; background:var(--cx-step); border-radius:14px; color:var(--cx-dim); font-size:14px; }
.metrics div { flex:1; }
.metrics b { display:block; color:var(--cx-letter); font-size:clamp(26px,4cqi,44px); overflow-wrap:anywhere; }
.metrics .best,.changed .slot { color:var(--cx-gold); }
.gain { background:var(--cx-card); font-size:17px; }
.up { color:var(--cx-up); }
.down { color:var(--cx-down); }
summary { cursor:pointer; font-weight:600; }
dl { display:grid; grid-template-columns:auto minmax(0,1fr); gap:10px 18px; margin-bottom:0; font-size:14px; }
dt,.slot { color:var(--cx-dim); }
dd { margin:0; overflow-wrap:anywhere; }
.pieces { display:grid; grid-template-columns:repeat(5,minmax(0,1fr)); gap:12px; }
.pieces > div { min-width:0; border-radius:12px; border:1px solid var(--cx-step-2); overflow:hidden; }
.pieces .changed { border-color:var(--cx-gold); }
.slot { background:var(--cx-step); font-size:13px; font-weight:600; padding:8px 12px; }
.changed .slot { background:var(--cx-picked); }
@container single-calculator (max-width:1100px) { .pieces { grid-template-columns:repeat(3,minmax(0,1fr)); } }
@container single-calculator (max-width:820px) {
    .comparison { padding:14px; }
    .metrics { grid-template-columns:repeat(2,minmax(0,1fr)); }
    .gain { grid-column:1/-1; justify-self:start; }
    .metrics b { font-size:clamp(24px,6cqi,34px); }
    .pieces { grid-template-columns:repeat(2,minmax(0,1fr)); }
    header button { min-height:40px; }
}
@container single-calculator (max-width:480px) {
    .pieces { grid-template-columns:minmax(0,1fr); }
    .metrics { grid-template-columns:minmax(0,1fr); }
    header button:first-of-type { margin-left:0; }
}
</style>
