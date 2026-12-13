<script setup>
import {computed,inject,ref} from 'vue'
import CharacterAvatarOptions from '@/components/select/CharacterAvatarOptions.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import UiButton from '@/components/ui/UiButton.vue'
import {trainingRule} from './artifact-competition'
import {matchRoleOptions} from './artifact-matching'

const emit=defineEmits(['confirm','close'])
const catalog=inject('artifactMatch')
const {people,input,suggestPeople}=inject('appraisalCompetition')
const selected=ref(new Set(people.value.length ? people.value : suggestPeople()))
const showSuggestion=ref(!people.value.length && selected.value.size>0)
const onlySelected=ref(false)
const onlyOwned=ref(false)
const all=matchRoleOptions.map(o=>o.value)
const owned=computed(()=>new Set([...catalog.owned,...Object.values(input.value.owners)]))
const groups=computed(()=>[
    {label:'已拥有',names:all.filter(name=>owned.value.has(name))},
    {label:'重点培养',names:all.filter(name=>catalog.preferences.favorites.includes(name))},
    {label:'全部角色',names:all},
])
const visible=computed(()=>matchRoleOptions.filter(({value})=>
    (!onlyOwned.value || owned.value.has(value)) && (!onlySelected.value || selected.value.has(value))))
function toggle(name) {
    showSuggestion.value=false
    if (selected.value.has(name)) selected.value.delete(name)
    else selected.value.add(name)
}
function select(names) {
    showSuggestion.value=false
    selected.value=new Set(names)
    onlySelected.value=false
}
</script>

<template>
    <UiDialog :model-value="true" title="我想养的角色" width="780px" content-class="art-filter-sheet"
        @update:model-value="emit('close')">
        <template #toolbar>
            <div class="training-tools">
                <p>只按选中的角色分析，已穿戴、锁定和手动保护的圣遗物仍会保留。</p>
                <p v-if="showSuggestion" class="suggestion">已预选角色等级 ≥{{ trainingRule.level }} 且穿戴至少 {{ trainingRule.pieces }} 件 +{{ trainingRule.enhancement }} 及以上圣遗物的角色，可手动调整。</p>
                <div class="shortcuts">
                    <UiButton v-for="g in groups" :key="g.label" size="small" :disabled="!g.names.length"
                        @click="select(g.names)">{{ g.label }}</UiButton>
                    <UiButton size="small" variant="ghost" :disabled="!selected.size" @click="select([])">清空</UiButton>
                </div>
            </div>
        </template>
        <template #default="{animateHeightChange}">
            <div class="training-grid">
                <CharacterAvatarOptions :options="visible" :selected="selected" :animate-height-change="animateHeightChange"
                    @select="toggle">
                    <template #searchFilter>
                        <UiCheckbox v-model="onlyOwned" label="账号里已有" class="owned-filter">账号里已有</UiCheckbox>
                    </template>
                </CharacterAvatarOptions>
            </div>
        </template>
        <template #footer>
            <div class="training-actions">
                <UiButton size="small" :variant="onlySelected?'primary':'outline'" :aria-pressed="onlySelected"
                    @click="onlySelected=!onlySelected">已选 {{ selected.size }} 人</UiButton>
                <UiButton @click="emit('close')">取消</UiButton>
                <UiButton variant="primary" :disabled="!selected.size" @click="emit('confirm',[...selected])">确认并分析</UiButton>
            </div>
        </template>
    </UiDialog>
</template>

<style scoped>
.training-tools p {margin:0 0 10px;color:var(--cx-dim);font-size:13px;line-height:1.6}
.training-tools .suggestion {margin-top:-6px;font-size:12px}
.shortcuts,.training-actions {display:flex;align-items:center;gap:8px;width:100%}
.shortcuts button:last-child {margin-left:auto}
.training-actions {padding-top:10px;border-top:1px solid var(--cx-step-2)}
.training-actions button:first-child {margin-right:auto}
.owned-filter {min-height:40px;white-space:nowrap}
.training-grid :deep(.character-options) {grid-template-columns:repeat(8,minmax(0,1fr));gap:6px}
.training-grid :deep(.character-choice) {height:auto;min-width:0;white-space:normal;line-height:1.35}
.training-grid :deep(.character-thumb) {width:100%;max-width:62px;aspect-ratio:1;height:auto;position:relative}
.training-grid :deep([aria-pressed="false"] img) {opacity:.78}
.training-grid :deep([aria-pressed="true"] .character-thumb)::after {
    content:'✓';position:absolute;right:0;bottom:0;background:var(--cx-gold);color:var(--cx-gold-on);
    width:20px;line-height:20px;font-size:14px;font-weight:700;border-radius:8px 0 0 0;
}
@media(max-width:720px) {
    .training-grid :deep(.character-options) {grid-template-columns:repeat(4,minmax(0,1fr))}
    .shortcuts,.training-actions {gap:5px;flex-wrap:wrap}
    .shortcuts button,.training-actions button {min-height:36px;padding-inline:8px}
}
</style>
