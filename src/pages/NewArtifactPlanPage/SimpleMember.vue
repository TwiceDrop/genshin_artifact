<script setup>
import { computed, ref } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'
import SimpleSetPicker from './SimpleSetPicker.vue'
import CharacterAvatarOptions from '@/components/select/CharacterAvatarOptions.vue'
import { useI18n } from '@/i18n/i18n'
import characters from '@/assets/_gen_character'
import { weaponData } from '@weapon'
import { companions, representativeHits } from '@/algorithms/simple-calculation.mjs'
import { usePresetStore } from '@/store/pinia/preset'
import { useMiyousheStore } from '@/store/pinia/miyoushe'

const props = defineProps({ member: Object, index: Number, taken: Array, disabled: Boolean })
const emit = defineEmits(['change'])
const { ta } = useI18n()
const presets = usePresetStore()
const roster = useMiyousheStore()
const picking = ref(false)
const target = computed(() => props.index === 0)
const label = computed(() => target.value ? '目标角色' : '队友 ' + props.index)
const title = name => ta(characters[name].nameLocale)
const choices = computed(() => (target.value ? Object.keys(representativeHits) : companions).map(value => {
    const { avatar, star, element } = characters[value]
    return { value, label: title(value), avatar, star, element }
}))
const added = computed(() => new Set(props.taken.filter(name => name && name !== props.member.name)))
const available = name => presets.allFlat.value.filter(({item}) => item.character.name === name &&
    (!item.miyousheKey || item.miyousheKey.split(':')[0] === String(roster.selectedUid.value)))
const options = computed(() => available(props.member.name).map(({ name }) => ({ value: name, label: presets.displayName(name) })))
const chooseProfile = computed(() => options.value.length > (props.member.skipPreset ? 1 : 0))
const profileLabel = computed(() => props.member.skipPreset ? '角色资料' : '角色预设')
const item = computed(() => props.member.profile)
function pick(name) {
    picking.value = false
    if (name === props.member.name) return
    const list = available(name)
    const selected = list.find(p => p.item.miyousheKey) || (list.length === 1 ? list[0] : null)
    emit('change', { name, preset: selected?.name || '', skipPreset: !list.length, set: 'any' })
}
function updateSlot(change) {
    const { name, profileName, skipPreset, set } = props.member
    emit('change', { name, preset: profileName, skipPreset, set, ...change })
}
</script>

<template>
    <article class="member" :class="{target, empty: !member.name}">
        <header><strong>{{ label }}</strong>
            <UiButton v-if="member.name && !target" size="small" :disabled="disabled" @click="pick('')">移出</UiButton>
        </header>
        <button type="button" class="identity" :disabled="disabled" :aria-label="label + ' · 选择角色'" @click="picking = true">
            <template v-if="member.name">
                <img class="portrait" :src="characters[member.name].avatar" alt="" />
                <span class="identity-text"><b>{{ title(member.name) }}</b>
                    <span v-if="item">Lv.{{ item.character.level }} · {{ item.character.constellation }} 命</span>
                    <span v-if="item?.weapon">{{ ta(weaponData[item.weapon.name].nameLocale) }}</span>
                </span>
                <i-ep-arrow-down aria-hidden="true" />
            </template>
            <template v-else><span class="plus" aria-hidden="true">＋</span>{{ target ? '选择角色' : '添加队友' }}</template>
        </button>
        <div v-if="member.name" class="controls" :class="{ single: !chooseProfile }">
            <UiSegmentedControl v-if="options.length" :disabled="disabled" :model-value="member.skipPreset ? 'skip' : 'preset'"
                :label="label + '来源'" :options="[{value:'preset',label:'预设'},{value:'skip',label:'跳过预设'}]"
                @update:model-value="updateSlot({ skipPreset: $event === 'skip', set: 'any' })" />
            <div v-if="chooseProfile" class="field">
                <span>{{ profileLabel }}</span>
                <UiSelect :disabled="disabled" :model-value="member.profileName" :options="options"
                    :label="label + (member.skipPreset ? '角色资料' : '预设')"
                    @update:model-value="updateSlot({ preset: $event, set: member.skipPreset ? member.set : 'any' })" />
            </div>
            <div class="field" :class="{pending: !target && !member.preset && member.set === 'any'}">
                <span>{{ target ? '配装套装' : member.preset && member.set !== 'any' ? '模拟穿戴' : '圣遗物套装' }}</span>
                <SimpleSetPicker :member="member" :target="target" :disabled="disabled" :label="label + '圣遗物套装'"
                    @select="updateSlot({ set: $event })" />
            </div>
        </div>
        <UiDialog v-model="picking" :title="label" width="min(720px, 94vw)" v-slot="{ animateHeightChange }">
            <CharacterAvatarOptions :options="choices" :selected="member.name" :added="added"
                :animate-height-change="animateHeightChange" @select="pick" />
        </UiDialog>
    </article>
</template>

<style scoped>
.member { display:flex; flex-direction:column; min-width:0; padding:16px; gap:12px; border:1px solid var(--cx-step-2); border-radius:var(--cx-radius); background:var(--cx-card); }
.member.target { border-color:var(--cx-gold); }
.member.empty:not(.target) { border-style:dashed; }
header,.identity { display:flex; align-items:center; justify-content:space-between; gap:10px; }
header { min-height:28px; color:var(--cx-dim); font-size:14px; }
.target strong { color:var(--cx-gold); }
button { font:inherit; color:inherit; cursor:pointer; }
.identity { border:0; padding:10px; border-radius:12px; background:var(--cx-step); text-align:left; min-height:82px; }
.identity-text { flex:1; min-width:0; display:grid; font-size:13px; color:var(--cx-dim); }
.identity-text span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.identity-text b { font-size:16px; color:var(--cx-letter); }
.empty .identity { flex:1; justify-content:center; flex-direction:column; color:var(--cx-dim); }
.plus { font-size:28px; line-height:1; color:var(--cx-gold); }
.portrait { display:block; flex:none; width:56px; height:56px; object-fit:cover; border-radius:10px; background:var(--cx-step-2); }
.controls { display:grid; grid-template-columns:minmax(0,1fr); gap:8px; align-content:start; }
.controls :deep(.ui-segmented) { align-self:start; }
.controls :deep(.ui-segment) { flex:1; white-space:nowrap; }
.field { min-width:0; display:grid; grid-template-columns:minmax(0,1fr); gap:5px; font-size:13px; color:var(--cx-dim); }
.pending :deep(.set-trigger) { border-color:var(--cx-gold); }
.controls :deep(.select-trigger) { width:100%; min-width:0; min-height:40px; }
.identity:hover:enabled { background:var(--cx-picked); }
button:focus-visible { outline:2px solid var(--cx-gold); outline-offset:2px; }
@container single-calculator (max-width:820px) {
    .member { padding:12px; gap:8px; }
    .portrait { width:48px; height:48px; }
    .empty .identity { flex-direction:row; min-height:48px; }
    .controls :deep(button) { min-height:40px; }
    .controls { grid-template-columns:repeat(2,minmax(0,1fr)); }
    .controls :deep(.ui-segmented) { grid-column:1/-1; }
    .field { font-size:12px; }
    .controls.single .field { grid-column:1/-1; }
}
</style>
