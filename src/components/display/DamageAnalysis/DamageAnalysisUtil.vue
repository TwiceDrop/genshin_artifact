<template>
    <section v-if="arr.length" class="themed-composition" :class="{ 'many-sources': arr.length >= 5 }">
        <header class="source-heading" :title="String(result)">
            <span>{{ title }}</span>
            <strong>{{ result }}</strong>
        </header>
        <div v-for="item in arr" :key="item.name" class="item" :class="{ excluded: !item.checked }">
            <UiCheckbox v-model="item.checked" class="source-toggle">
                <span>{{ sourceName(item.name) }}</span>
            </UiCheckbox>
            <UiNumberInput :model-value="Number(formatValue(item.value))" step="any"
                :aria-label="sourceName(item.name)" @update:model-value="item.value = $event" />
        </div>
    </section>
</template>

<script>
import { inject } from 'vue'
import { damageSourceName } from '@/algorithms/damage-source-names.mjs'
import {useI18n} from '@/i18n/i18n'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import UiNumberInput from '@/components/ui/UiNumberInput.vue'

export default {
    name: "DamageAnalysisUtil",
    components: { UiCheckbox, UiNumberInput },
    props: {
        arr: {},
        precision: {type: Number, default: 2},
        title: {
            default: "title"
        },
    },
    setup() {
        const {ta} = useI18n()
        const entries = inject('damageSourceBuffs', null)
        return { sourceName: name => damageSourceName(name, ta, entries?.value) }
    },
    methods: {
        formatValue(value) { return String(Number(Number.parseFloat(value).toFixed(this.precision ?? 2))) },
    },
    computed: {
        result() {
            let s = 0
            for (let item of this.arr) {
                if (item.checked) {
                    s += parseFloat(item.value)
                }
            }
            const scale = 10 ** (this.precision ?? 2)
            return Math.round(s * scale) / scale
        }
    }
}
</script>

<style scoped>
.item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 96px;
    align-items: center;
    gap: 8px;
    margin: 0 10px;
    padding: 4px 0;
}
.item + .item { border-top: 1px solid color-mix(in srgb, var(--cx-step-2) 45%, transparent); }
.item .source-toggle { min-width: 0; gap: 7px; line-height: 1.45; align-self: stretch; }
.source-toggle span { overflow-wrap: anywhere; text-wrap: pretty; }
.item input.ui-number-input {
    width: 100%;
    min-width: 0;
    min-height: 30px;
    padding: 4px 6px;
    text-align: right;
    font-size: 13px;
    border-color: color-mix(in srgb, var(--cx-step-2) 70%, transparent);
    border-radius: 6px;
    appearance: textfield;
}
.item input::-webkit-inner-spin-button { appearance: none; }
.item input.ui-number-input:focus { border-color: var(--cx-gold); }
.excluded .source-toggle span { color: var(--cx-dim); text-decoration: line-through; }
.excluded input:not(:focus) { color: var(--cx-dim); background: var(--cx-step); }
@container damage (max-width: 639px) {
    .item .source-toggle, .item input.ui-number-input { min-height: 36px; }
}
@container damage (max-width: 280px) {
    .item { grid-template-columns: minmax(0, 1fr); gap: 0; }
    .item input.ui-number-input { justify-self: end; width: calc(100% - 25px); }
}
</style>
