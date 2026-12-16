<template>
    <div class="migrated-config">
        <h3 class="config-title">{{ title }}<UiHoverDetails v-if="help" enabled :tap-label="title + ' ?'" side="top">
            <template #trigger><button type="button" class="config-help" :aria-label="title + ' ?'">?</button></template>
            <span class="config-help-text">{{ help }}</span>
        </UiHoverDetails></h3>

            <div v-if="type === 'float' || type === 'int'" class="config-number">
                <UiSlider :model-value="modelValue" :label="title" :min="params.min" :max="params.max"
                    :step="type === 'float' ? 0.1 : 1" @update:model-value="handleChangeValue" />
                <UiNumberInput v-if="type === 'float'" :model-value="modelValue" :aria-label="title"
                    :min="params.min" :max="params.max" :step="0.1" @update:model-value="handleChangeValue" />
                <output v-else-if="showIntegerValue">{{ modelValue }}</output>
            </div>
            <UiNumberInput v-else-if="type === 'intInput'" :model-value="modelValue" :aria-label="title" :min="params.min" :max="params.max"
                :step="1" @update:model-value="handleChangeValue" />
            <div v-else-if="type === 'floatPercentageInput' || type === 'floatInput'" class="config-number">
                <UiInput :model-value="modelValue" :aria-label="title" inputmode="decimal" @change="commitInputValue" />
                <span v-if="type === 'floatPercentageInput'" aria-hidden="true">%</span>
            </div>
            <label v-else-if="type === 'bool'" class="config-switch">
                <UiSwitch :model-value="modelValue" :aria-label="title" @update:model-value="handleChangeValue" />
                <span>{{ modelValue ? '是' : '否' }}</span>
            </label>
            <SelectElementType v-else-if="type === 'element4' || type === 'element8'" shadcn
                :model-value="modelValue" :label="title" :elements="type === 'element4' ? elements.slice(0, 4) : elements"
                @update:model-value="handleChangeValue" />
            <SelectElementMulti v-else-if="type === 'element8multi'" shadcn :model-value="modelValue" :label="title"
                @update:model-value="handleChangeValue" />
            <SelectSkillType v-else-if="type === 'skill4'" shadcn :model-value="modelValue" :label="title"
                @update:model-value="handleChangeValue" />
            <UiSegmentedControl v-else-if="type === 'option'" :model-value="String(modelValue)" :label="title"
                :options="params.options.map((label, index) => ({ label, value: String(index) }))"
                @update:model-value="handleChangeValue(Number($event))" />
    </div>
</template>

<script>
import SelectElementType from "@c/select/SelectElementType"
import SelectElementMulti from "@c/select/SelectElementMulti"
import SelectSkillType from "@c/select/SelectSkillType"
import UiHoverDetails from "@c/ui/UiHoverDetails.vue"
import UiInput from "@c/ui/UiInput.vue"
import UiNumberInput from "@c/ui/UiNumberInput.vue"
import UiSegmentedControl from "@c/ui/UiSegmentedControl.vue"
import UiSlider from "@c/ui/UiSlider.vue"
import UiSwitch from "@c/ui/UiSwitch.vue"

const elements = ['Pyro', 'Cryo', 'Electro', 'Hydro', 'Anemo', 'Geo', 'Dendro', 'Physical']

export default {
    name: "ConfigItem",
    components: { SelectSkillType, SelectElementType, SelectElementMulti, UiHoverDetails, UiInput, UiNumberInput, UiSegmentedControl, UiSlider, UiSwitch },
    props: {
        modelValue: {},
        type: {},
        params: {},
        title: {},
        help: String,
        shadcn: Boolean,
        showIntegerValue: Boolean,
    },
    emits: ["update:modelValue"],
    data() {
        return { elements }
    },
    methods: {
        commitInputValue(event) {
            const input = event.target
            const value = input.value === '' ? 0 : Number.parseFloat(input.value)
            if (!Number.isFinite(value)) {
                input.value = String(this.modelValue)
                return
            }
            input.value = String(value)
            this.handleChangeValue(value)
        },
        handleInputValue(value) {
            let v = 0
            if (value === "") {
                v = 0
            } else {
                v = parseFloat(value)
                if (isNaN(v)) {
                    v = 0
                }
            }
            
            this.handleChangeValue(v)
        },

        handleChangeValue(value) {
            if (value !== this.modelValue) {
                this.$emit("update:modelValue", value)
            }
        },
    }
}
</script>

<style lang="scss" scoped>
.config-title {
    font-size: 12px;
    color: #666666;
    margin: 0 0 12px 0;
}

.config-help {
    display: inline-grid;
    place-items: center;
    width: 15px;
    height: 15px;
    margin-inline-start: 5px;
    padding: 0;
    vertical-align: middle;
    border: 1px solid currentColor;
    border-radius: 50%;
    background: transparent;
    color: inherit;
    font: inherit;
    line-height: 1;
    cursor: help;
}

.config-help-text {
    display: block;
    max-width: min(32em, calc(100vw - 48px));
    font-size: 12px;
    line-height: 1.6;
    white-space: pre-line;
    overflow-wrap: anywhere;
}

.migrated-config .config-title { color: var(--cx-letter); margin-bottom: 6px; font-size: 13px; }
.migrated-config .config-help:focus-visible { outline: 2px solid var(--cx-gold); outline-offset: 2px; }
.config-number, .config-switch { display: flex; align-items: center; gap: 8px; min-width: 0; }
.config-switch { color: var(--cx-letter); font-size: 13px; }

// .config-item {
//     margin-bottom: 8px;

//     &:last-of-type {
//         margin-bottom: 0;
//     }
// }
</style>
