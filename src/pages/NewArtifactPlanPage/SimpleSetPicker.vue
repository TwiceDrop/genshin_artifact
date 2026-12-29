<script setup>
import { computed, onDeactivated, ref } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiSearchInput from '@/components/ui/UiSearchInput.vue'
import { artifactsData } from '@/assets/artifacts'
import { getArtifactThumbnailURL } from '@util/utils'
import { useI18n } from '@/i18n/i18n'
import { presetSets } from '@/algorithms/artifact-set-summary.mjs'
import { artifactLevelCaps } from '@/algorithms/artifact-substat-rolls.mjs'
import { simpleMinArtifactLevel } from '@/algorithms/simple-calculation.mjs'

const props = defineProps({ member: Object, target: Boolean, disabled: Boolean, label: String })
const emit = defineEmits(['select'])
const { ta } = useI18n()
const open = ref(false)
const search = ref('')
const setName = key => ta(artifactsData[key].nameLocale)
const choices = computed(() => Object.values(artifactsData)
    .filter(set => set.effect4 != null && (!props.target || artifactLevelCaps[set.maxStar] >= simpleMinArtifactLevel))
    .sort((a, b) => b.maxStar - a.maxStar)
    .map(set => ({ key: set.eng, label: setName(set.eng) })))
const visible = computed(() => {
    const query = search.value.trim().toLowerCase()
    return choices.value.filter(set => set.label.toLowerCase().includes(query))
})
const base = computed(() => {
    if (props.target) return { label: '不限套装' }
    if (!props.member.preset) return { label: '选择套装' }
    return presetSets(props.member.items, setName)
})
const selected = computed(() => props.member.set === 'any' ? base.value : { key: props.member.set, label: setName(props.member.set) })
function choose(key) {
    open.value = false
    if (key !== props.member.set) emit('select', key)
}
onDeactivated(() => { open.value = false })
</script>

<template>
    <UiButton class="set-trigger" :disabled="disabled" :aria-label="label + ' · ' + selected.label"
        aria-haspopup="dialog" :aria-expanded="open" @click="search = ''; open = true">
        <img v-if="selected.key" :src="getArtifactThumbnailURL(selected.key)" alt="" />
        <span>{{ selected.label }}</span><i-ep-arrow-down aria-hidden="true" />
    </UiButton>
    <UiDialog v-model="open" :title="label" width="min(740px, 94vw)">
        <template #toolbar>
            <div class="set-tools">
                <UiSearchInput v-model="search" placeholder="搜索套装" />
                <UiButton v-if="target || member.preset" class="base-choice" :aria-pressed="member.set === 'any'" @click="choose('any')">
                    <img v-if="base.key" :src="getArtifactThumbnailURL(base.key)" alt="" />
                    <span>{{ target ? base.label : '角色预设 · ' + base.label }}</span>
                </UiButton>
            </div>
        </template>
        <div v-if="visible.length" class="set-grid">
            <UiButton v-for="set in visible" :key="set.key" :aria-pressed="member.set === set.key" @click="choose(set.key)">
                <img :src="getArtifactThumbnailURL(set.key)" alt="" loading="lazy" /><span>{{ set.label }}</span>
            </UiButton>
        </div>
        <p v-else role="status">暂无结果</p>
    </UiDialog>
</template>

<style scoped>
.set-trigger,.base-choice,.set-grid button { min-width:0; min-height:40px; justify-content:flex-start; text-align:left; gap:8px; }
.set-trigger span,.base-choice span,.set-grid span { min-width:0; overflow-wrap:anywhere; }
.set-trigger img,.base-choice img { flex:none; width:24px; height:24px; }
.set-trigger svg { margin-inline-start:auto; flex:none; }
.set-tools { display:grid; gap:10px; padding-bottom:12px; }
.set-grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(148px,1fr)); gap:8px; }
.set-grid button { min-height:54px; padding:7px; }
.set-grid img { width:36px; height:36px; object-fit:contain; flex:none; }
.set-grid button[aria-pressed=true],.base-choice[aria-pressed=true] { background:var(--cx-picked); border-color:var(--cx-gold); }
@media (max-width:480px) {
    .set-grid { grid-template-columns:repeat(2,minmax(0,1fr)); gap:6px; }
    .set-grid button { font-size:12px; gap:5px; padding:6px; }
    .set-grid img { width:30px; height:30px; }
}
</style>
