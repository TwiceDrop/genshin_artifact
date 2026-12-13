<script setup>
import { computed, inject, onDeactivated, reactive, ref, watch } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'
import ArtifactMatchFilter from './ArtifactMatchFilter.vue'
import ArtifactCompetitionFilter from './ArtifactCompetitionFilter.vue'
import { setLabels, useMatchWorker } from './artifact-matching'
import { probabilities, useCompetition } from './artifact-competition'

const props = defineProps({ items:Array, character:String, onlyHighLevel:Boolean })
const emit = defineEmits(['match', 'competition', 'update:character'])
const catalog = inject('artifactMatch')
const { account, input, settings, save, items:stock, profilesFor } = useCompetition()
const sections = [
    { value:'match', label:'适配筛选', trigger:'art-match-trigger' },
    { value:'competition', label:'竞争筛选', trigger:'competition-filter-trigger' },
]
// Only the applied filters and workers outlive the dialog. Each editor owns its unsaved draft.
const match = reactive({ ...useMatchWorker(0), applied:null, preset:'' })
const competition = reactive({ ...useMatchWorker(0), applied:null, preset:'' })
const filters = { match, competition }
const active = computed(() => sections.filter(section => filters[section.value].applied)
    .map(section => ({ ...section, ...filters[section.value] })))
const open = ref(false)
const tab = ref('match')
const editor = ref(null)
function show(section) {
    tab.value = section
    open.value = true
}
function reset(key) {
    const state = filters[key]
    state.cancel()
    state.applied = null
    state.result = null
    state.error = ''
    emit(key, null)
    open.value = false
}
onDeactivated(() => { open.value = false })
watch(() => catalog.key, () => reset('match'))
watch(account, () => reset('competition'))

// The score picker lists this build separately, while matching groups it under the character.
const stellar = computed(() => catalog.profiles.find(p => p.name === '薇斯纳' && !p.preset && !p.custom && p.options?.scoreMode === 'stellar'))
function fromToolbar(character) {
    return character === '薇斯纳·星扩散'
        ? { name:stellar.value.name, style:stellar.value.id }
        : { name:character, style:'' }
}
function toToolbar(filter) {
    return filter.name === '薇斯纳' && filter.style === stellar.value.id ? '薇斯纳·星扩散' : filter.name
}
function applyMatch(next, preset) {
    if (next.none) Object.assign(next,fromToolbar(props.character))
    else emit('update:character',toToolbar(next))
    match.applied = next
    match.preset = preset
    open.value = false
}
function applyCompetition(next, preset, rules) {
    if (JSON.stringify(rules) !== JSON.stringify(settings.value)) save(rules)
    competition.applied = next
    competition.preset = preset
    open.value = false
}
watch(() => props.character, character => {
    if (match.applied && toToolbar(match.applied) !== character) {
        match.applied = { ...match.applied, ...fromToolbar(character) }
    }
})
watch(() => match.applied && {
    profiles: catalog.profiles, items: props.items.filter(item => item.star === 5), filter: match.applied, sets: setLabels,
}, request => {
    if (request) {
        emit('match',null)
        match.run(request)
    }
}, { deep:true })
watch(() => match.result, output => { if (output) emit('match', new Set(output.ids)) })
const request = computed(() => {
    if (!competition.applied) return null
    const filter = { ...competition.applied }
    for (const key of probabilities) if (filter[key] != null) filter[key] /= 100
    const ids = props.items.filter(a => a.star === 5 && (!filter.unfinished || a.level < 20)).map(a => a.id)
    return { ...input.value, ids, filter }
})
watch(request, value => {
    if (value) {
        emit('competition',null)
        competition.run(value)
    }
}, {deep:true})
watch(() => competition.result, value => {
    if (value) emit('competition',{ order:new Map(value.ids.map((id,i) => [id,i])), sorted:!!competition.applied?.sort })
})
</script>

<template>
    <UiButton class="art-advanced-trigger" data-tour="artifacts.advanced" :aria-expanded="open" aria-haspopup="dialog" @click="show('match')">
        <i-ep-filter aria-hidden="true" />高级筛选<b v-if="active.length">{{ active.length }}</b>
    </UiButton>
    <div v-if="active.length" class="applied-filters">
        <div v-for="{value, label, trigger, applied, preset, progress, result, error} in active" :key="value" class="applied-filter">
            <div class="chip">
                <UiButton :class="trigger" @click="show(value)">
                    <span>{{ label }} · {{ preset }}<template v-if="applied.name && !(value === 'match' && applied.none)"> · {{ applied.name }}</template></span>
                    <b v-if="result"> · {{ result.ids.length }}</b>
                </UiButton>
                <UiButton :aria-label="'移除' + label" @click="reset(value)"><i-ep-close aria-hidden="true" /></UiButton>
            </div>
            <template v-if="progress">
                <progress :aria-label="label" :value="progress.done" :max="progress.total || 1" />
                {{ progress.done }}/{{ progress.total }}
                <UiButton @click="reset(value)">取消</UiButton>
            </template>
            <span v-if="error" role="alert">{{ error }}</span>
            <span v-if="result?.invalid" role="status">词条与强化等级不符，无法分析 · {{ result.invalid }}</span>
        </div>
        <UiButton class="art-advanced-reset" @click="active.forEach(section => reset(section.value))">重置筛选</UiButton>
    </div>
    <UiDialog v-model="open" title="高级筛选" width="600px" content-class="art-filter-sheet">
        <template #toolbar>
            <UiSegmentedControl v-model="tab" class="filter-tabs" label="高级筛选" :options="sections" />
        </template>
        <KeepAlive v-if="open">
            <ArtifactMatchFilter v-if="tab === 'match'" ref="editor" :initial="match.applied || fromToolbar(character)" @apply="applyMatch" />
            <ArtifactCompetitionFilter v-else ref="editor" :initial="competition.applied" :only-high-level="onlyHighLevel"
                :settings="settings" :stock="stock" :profiles-for="profilesFor" @apply="applyCompetition" />
        </KeepAlive>
        <template #footer>
            <div class="actions">
                <UiButton :class="tab === 'match' ? 'match-reset' : 'reset-competition'" @click="reset(tab)">重置筛选</UiButton>
                <UiButton :class="tab === 'match' ? 'match-apply' : 'apply-competition'" variant="primary"
                    :disabled="!editor || editor.disabled" @click="editor.apply()">应用筛选</UiButton>
            </div>
        </template>
    </UiDialog>
</template>

<style scoped>
.art-advanced-trigger, .art-advanced-reset, .actions > button, .applied-filter button { min-height:40px; }
.art-advanced-trigger b { border-radius:99px; min-width:18px; line-height:18px; font-size:12px; color:var(--cx-gold-on); background:var(--cx-gold); }
.filter-tabs { display:flex; }
.filter-tabs :deep(button) { flex:1; min-height:40px; }
.actions,.applied-filters,.applied-filter,.chip { display:flex; align-items:center; gap:8px; }
.actions { justify-content:flex-end; }
.applied-filters,.applied-filter { flex-wrap:wrap; min-width:0; max-width:100%; }
.applied-filters { order:1; flex-basis:100%; border-top:1px solid var(--cx-step-2); padding-top:10px; }
.applied-filter { font-size:13px; overflow-wrap:anywhere; }
.chip { gap:0; max-width:100%; border-radius:99px; background:var(--cx-picked); }
.chip button,.art-advanced-reset { background:transparent; border-color:transparent; color:var(--cx-gold); }
.chip button:first-child { min-width:0; padding-right:4px; border-radius:99px 0 0 99px; }
.chip button:last-child { flex:none; width:40px; border-radius:50%; }
.chip button:hover,.art-advanced-reset:hover { background:var(--cx-step-2); }
.chip span { white-space:nowrap; text-overflow:ellipsis; overflow:hidden; }
.chip b { flex:none; white-space:nowrap; }
progress { accent-color:var(--cx-gold); width:90px; }
@media(max-width:767px) {
    .actions > button { flex:1; }
    .art-advanced-trigger { padding-inline:6px; gap:4px; }
}
</style>
<style>
@media(max-width:767px) {
    .ui-dialog.art-filter-sheet {
        top:auto; bottom:0; left:0; transform:none; width:100% !important; max-width:100%;
        border-radius:18px 18px 0 0; padding-bottom:env(safe-area-inset-bottom); animation:none;
    }
    .art-filter-sheet .ui-dialog-close { flex-basis:40px; height:40px; }
    .art-filter-sheet .ui-segment { min-height:40px; }
}
</style>
