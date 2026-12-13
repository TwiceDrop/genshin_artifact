<script setup>
import { artifactFilterHelp as help } from '@/onboarding/guides.mjs'
import { computed, ref } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiHoverDetails from '@/components/ui/UiHoverDetails.vue'
import CharacterAvatarPicker from '@/components/select/CharacterAvatarPicker.vue'
import { matchRoleOptions } from './artifact-matching'

const props = defineProps({ choices:Array, filter:Object, roleNames:Set, disabled:Boolean })
defineEmits(['choose','role'])
const showHelp = ref(false)
const roles = computed(() => props.roleNames
    ? matchRoleOptions.filter(r => props.roleNames.has(r.value)) : matchRoleOptions)
// Match the actual criteria so hand edits never leave a stale preset selected.
const customized = computed(() => Object.entries(props.filter)
    .some(([key,v]) => key !== 'name' && v !== null && v !== false && v !== ''))
const selected = computed(() => props.choices.find(choice =>
    Object.entries(choice.values).every(([key,value]) => props.filter[key] === value)))
defineExpose({ selected })
</script>

<template>
    <div class="filter-presets">
        <div class="heading">
            <strong>我想找什么</strong>
            <UiButton size="small" :aria-expanded="showHelp" @click="showHelp = !showHelp">
                <i-ep-question-filled aria-hidden="true" />怎么用
            </UiButton>
        </div>
        <div v-if="showHelp" class="instructions">
            <ol>
                <li>{{ help.match }}</li>
                <li>{{ help.competition }}</li>
                <li>{{ help.results }}</li>
            </ol>
            <template v-for="choice in choices" :key="choice.label">
                <p v-if="choice.explanation"><strong>{{ choice.label }}　</strong>{{ choice.explanation }}</p>
                <p v-if="choice.note">{{ choice.note }}</p>
            </template>
            <p>{{ help.rank }}</p>
            <p>{{ help.replacement }}</p>
        </div>
        <div class="choices" :class="{ triple:choices.length === 3 }" role="group" aria-label="筛选预设">
            <UiHoverDetails v-for="choice in choices" :key="choice.label" :enabled="!!choice.explanation" side="top">
                <template #trigger>
                    <UiButton :aria-label="choice.label" :aria-pressed="selected === choice" @click="$emit('choose',choice.values)">
                        <span>{{ choice.label }}</span>
                        <i-ep-check v-if="selected === choice" aria-hidden="true" />
                    </UiButton>
                </template>
                <div class="preset-tip">
                    {{ choice.explanation }}
                    <div v-if="choice.note && !filter.name">{{ choice.note }}</div>
                </div>
            </UiHoverDetails>
        </div>
        <p v-if="!showHelp && selected?.hint" role="status" class="hint">{{ help[selected.hint] }}</p>
        <div v-if="!disabled" class="pickers" :class="{ paired:$slots.style && filter.name }">
            <div class="field">
                <span>适配角色</span>
                <CharacterAvatarPicker :model-value="filter.name" :options="roles" title="适配角色"
                    placeholder="全部角色" clearable @update:model-value="$emit('role',$event)" />
            </div>
            <div v-if="$slots.style && filter.name" class="field">
                <span>培养流派</span>
                <slot name="style" />
            </div>
        </div>
        <details class="advanced">
            <summary>
                <span>详细设置</span>
                <span v-if="selected?.summary" class="criteria">{{ selected.summary }}</span>
                <b v-else-if="!selected && customized">自定义</b>
                <i-ep-arrow-down aria-hidden="true" />
            </summary>
            <div class="advanced-body"><slot /></div>
        </details>
    </div>
</template>

<style scoped>
.filter-presets,.pickers,.field,.choices,.advanced-body { display:grid; grid-template-columns:minmax(0,1fr); gap:12px; }
.heading,summary { display:flex; align-items:center; justify-content:space-between; gap:8px; }
.heading { font-size:14px; }
/* Radix sets inline pointer events on portals inside modal dialogs. */
:global(.mona-hover-details:has(.preset-tip)) { pointer-events:none !important; }
.preset-tip { font-size:14px; line-height:1.65; }
.preset-tip div { margin-top:6px; color:var(--cx-dim); }
.hint { margin:0; line-height:1.6; color:var(--cx-dim); }
.instructions { line-height:1.65; background:var(--cx-step); border-radius:10px; padding:12px 14px; }
.instructions ol { margin:0; padding-left:20px; }
.instructions li::marker { color:var(--cx-gold); font-weight:600; }
.instructions li + li,.instructions p { margin:6px 0 0; }
.instructions p:first-of-type { padding-top:8px; margin-top:10px; border-top:1px solid var(--cx-step-2); }
.criteria { color:var(--cx-dim); font-size:12px; margin-left:auto; }
.choices { grid-template-columns:repeat(4,minmax(0,1fr)); gap:8px; }
.choices.triple { grid-template-columns:repeat(3,minmax(0,1fr)); }
.choices button { position:relative; min-height:46px; padding-inline:6px; }
.choices button[aria-pressed=true] { color:var(--cx-gold); background:var(--cx-picked); border-color:var(--cx-gold); }
.choices button svg { width:14px; height:14px; }
.pickers { margin-block:3px 5px; }
.paired { grid-template-columns:repeat(2,minmax(0,1fr)); }
.field { gap:7px; }
.field :deep(.select-trigger), .field :deep(.character-trigger) { min-width:0; min-height:40px; }
.field :deep(.character-trigger) { justify-content:space-between; font-weight:400; padding:5px 12px; }
.field :deep(.character-trigger span) { flex:1; text-align:left; }
.field :deep(.character-trigger::after) { content:''; flex:none; width:6px; height:6px; border:solid var(--cx-dim); border-width:0 1.5px 1.5px 0; transform:translateY(-2px) rotate(45deg); }
.advanced { border-block:1px solid var(--cx-step-2); }
.advanced > summary { min-height:44px; cursor:pointer; list-style:none; }
.advanced > summary::-webkit-details-marker { display:none; }
.advanced > summary svg { color:var(--cx-dim); }
.advanced[open] > summary svg { transform:rotate(180deg); }
.advanced > summary b { color:var(--cx-gold); margin-left:auto; }
.advanced-body { padding:6px 0 14px; }
@media(max-width:565px) {
    .choices { grid-template-columns:repeat(2,minmax(0,1fr)); }
    .choices.triple { grid-template-columns:minmax(0,1fr); gap:6px; }
    .choices button { min-height:40px; }
    .paired { grid-template-columns:minmax(0,1.2fr) minmax(0,1fr); gap:10px; }
    .field :deep(.character-trigger) { padding-inline:7px; gap:4px; }
    .field :deep(.character-clear) { padding-inline:7px; }
    .field :deep(.select-trigger) { padding-inline:8px; gap:6px; }
}
@media(max-width:349px) {
    .paired { grid-template-columns:minmax(0,1fr); }
}
</style>
