<template>
    <UiSegmentedControl :model-value="modelValue" :options="options" :label="label"
        @update:model-value="$emit('update:modelValue', $event)" />

</template>

<script>
import {useI18n} from "../../i18n/i18n"
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'

export default {
    name: "SelectSkillType",
    components: { UiSegmentedControl },
    props: {
        modelValue: {
            type: String,
            required: true,
        },
        shadcn: Boolean,
        label: String,
    },
    emits: ["update:modelValue"],
    computed: {
        options() {
            return [
                { value: 'NormalAttack', label: this.t('skillType.a') },
                { value: 'ChargedAttack', label: this.t('skillType.b') },
                { value: 'ElementalSkill', label: this.t('skillType.e') },
                { value: 'ElementalBurst', label: this.t('skillType.q') },
            ]
        },
    },
    setup() {
        const { t } = useI18n()

        return {
            t
        }
    }
}
</script>
