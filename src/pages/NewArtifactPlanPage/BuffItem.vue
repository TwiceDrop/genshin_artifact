<template>
    <article class="buff-root" :class="{ inactive: lock }" :aria-label="displayName">
        <div class="buff-heading">
            <img v-if="!owner && data.badge" :src="data.badge" alt="" />
            <strong class="buff-title">{{ shortName }}</strong>
            <UiHoverDetails v-if="description && data.nameLocale" enabled :tap-label="detailsLabel" side="top">
                <template #trigger>
                    <button type="button" class="icon-action buff-info" :aria-label="detailsLabel">
                        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                            stroke-width="1.7" stroke-linecap="round" aria-hidden="true">
                            <circle cx="12" cy="12" r="9.5" />
                            <path d="M12 11v5" />
                            <circle cx="12" cy="7.8" r="1.1" fill="currentColor" stroke="none" />
                        </svg>
                    </button>
                </template>
                <div class="buff-hint">
                    <strong>{{ displayName }}</strong>
                    <div v-html="description" />
                </div>
            </UiHoverDetails>
            <UiSwitch :model-value="!lock" :aria-label="`${lock ? '启用' : '停用'}${displayName}`"
                @update:model-value="emits('toggle')" />
            <UiDropdownMenu>
                <template #trigger>
                    <button type="button" class="icon-action" :aria-label="`更多操作 · ${displayName}`" title="更多操作">
                        <i-ep-more-filled aria-hidden="true" />
                    </button>
                </template>
                <UiDropdownMenuItem @select="emits('delete')">
                    <IconEpDelete aria-hidden="true" />删除
                </UiDropdownMenuItem>
            </UiDropdownMenu>
        </div>
        <p v-if="description && !data.nameLocale" class="buff-detail" v-html="description" />

        <item-config
            v-if="fields.length > 0 && (!MOONLIGHT_SETS.includes(buff.name) || buffConfig?.[buff.name]?.effect_active === false)"
            :model-value="props.buffConfig"
            @update:modelValue="handleChangeConfig"
            :item-name="props.buff.name"
            shadcn show-integer-value bg="transparent"
            :configs="fields"
        ></item-config>
    </article>
</template>

<script setup lang="ts">
import { editableBuffFields, isBuffEnabled } from '@/algorithms/buff-groups/index.mjs'
import { MOONLIGHT_SETS } from '../../../beta-data/moonsign.mjs'
import { buffData, formatBuffDescription } from "@buff"

import ItemConfig from "@c/config/ItemConfig"
import { computed } from 'vue'
import UiHoverDetails from '@/components/ui/UiHoverDetails.vue'
import UiSwitch from '@/components/ui/UiSwitch.vue'
import UiDropdownMenu from '@/components/ui/UiDropdownMenu.vue'
import UiDropdownMenuItem from '@/components/ui/UiDropdownMenuItem.vue'
import {type BuffEntry} from "@/composables/buff"

import IconEpDelete from "~icons/ep/delete"
import {useI18n} from "@/i18n/i18n";

const { ta } = useI18n()

interface Props {
    buff: BuffEntry,
    buffConfig: any
    owner?: string
}

const props = defineProps<Props>()

interface Emits {
    (e: "update:buffConfig", v: any): void,
    (e: "delete"): void,
    (e: "toggle"): void,
}

const emits = defineEmits<Emits>()

function handleChangeConfig(v: any) {
    emits("update:buffConfig", v)
}

const data = computed((): any => {
    return buffData[props.buff.name] || { config: [], badge: '' }
})

const displayName = computed(() => data.value.nameLocale ? ta(data.value.nameLocale) : `已移除的 BUFF：${props.buff.name}`)

const detailsLabel = computed(() => `效果说明 · ${displayName.value}`)
const shortName = computed(() => {
    const name = displayName.value
    return props.owner && name.startsWith(props.owner + '-') ? name.slice(props.owner.length + 1) : name
})

const fields = computed(() => editableBuffFields(data.value))
const lock = computed(() => !isBuffEnabled(props.buff))

const description = computed(() => {
    if (!buffData[props.buff.name]) return '此旧配置已不再提供计算。可删除或停用这一项后继续，其他已保存配置会保留。'
    return data.value.description ? formatBuffDescription(props.buff.name, ta(data.value.description), props.buffConfig?.[props.buff.name]?.q_level) : null
})
</script>

<style scoped>
.buff-root { container: buff-item / inline-size; color: var(--cx-letter); }
.buff-heading { display: flex; align-items: center; gap: 6px; min-height: 36px; }
.buff-heading img { width: 34px; height: 34px; flex: none; object-fit: contain; }
.buff-title { min-width: 0; font-size: 14px; line-height: 1.5; overflow-wrap: anywhere; }
.buff-heading :deep(.ui-switch) { margin-inline-start: auto; }
.icon-action {
    display: grid;
    place-items: center;
    flex: 0 0 32px;
    height: 32px;
    padding: 0;
    font-size: 16px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--cx-dim);
    cursor: pointer;
}
.icon-action:hover, .icon-action[aria-expanded="true"] { background: var(--cx-picked); color: var(--cx-letter); }
.icon-action:focus-visible { outline: 2px solid var(--cx-gold); }
.buff-info:is(:hover, :focus-visible, [aria-expanded="true"]) { color: var(--cx-gold); }
.buff-hint { font-size: 13px; line-height: 1.65; overflow-wrap: anywhere; }
.buff-hint strong { display: block; margin-bottom: 5px; font-size: 14px; line-height: 1.45; }
.buff-detail { margin: 4px 0 8px; color: var(--cx-dim); font-size: 13px; line-height: 1.65; overflow-wrap: anywhere; }
.buff-root :deep(.config-root) { padding: 4px 0 2px; }
.buff-root :deep(.config) {
    display: grid;
    grid-template-columns: minmax(95px, 28%) minmax(0, 1fr);
    align-items: center;
    gap: 10px;
    margin-bottom: 6px;
}
.buff-root :deep(.config-title) { font-weight: 500; margin: 0; font-size: 13px; overflow-wrap: anywhere; }
.buff-root :deep(.config-number output) {
    min-width: 34px;
    color: var(--cx-letter);
    font-weight: 650;
    font-size: 14px;
    font-variant-numeric: tabular-nums;
    text-align: center;
}
.inactive .buff-title, .inactive :deep(.config-title) { color: var(--cx-dim); }
.inactive :deep(.ui-slider-range) { background: var(--cx-dim); }
html[data-color-mode="dark"] .buff-root:not(.inactive) .buff-heading {
    background: var(--cx-picked);
    border-radius: 7px;
    box-shadow: inset 3px 0 var(--cx-gold);
    padding-inline-start: 8px;
}
@container buff-item (max-width: 390px) {
    .buff-heading { gap: 3px; }
    .buff-heading img { width: 28px; height: 28px; }
    .buff-title { font-size: 13px; }
    .icon-action { flex-basis: 34px; height: 38px; }
    .buff-root :deep(.config) { grid-template-columns: minmax(0, 1fr); gap: 2px; }
}
</style>
