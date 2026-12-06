<template>
  <div class="artifact-score-mode">
    <UiSegmentedControl :model-value="modelValue ? 'dynamic' : 'miao'" :options="options" :disabled="disabled"
      label="圣遗物评分方式" @update:model-value="$emit('update:modelValue', $event === 'dynamic')" />
    <UiHoverDetails :enabled="!helpOpen" side="bottom">
      <template #trigger>
        <span class="score-help-trigger">
          <UiPopover v-model:open="helpOpen" :label="helpLabel">
            <template #trigger>
              <UiButton size="small" variant="ghost" class="score-help-button" :aria-label="helpLabel">
                <i-ep-question-filled aria-hidden="true" />
              </UiButton>
            </template>
            <div class="score-help-text">
              <p v-for="item in options" :key="item.value"><strong>{{ item.label }}：</strong>{{ item.description }}</p>
            </div>
          </UiPopover>
        </span>
      </template>
      <div class="score-help-text">
        <p v-for="item in options" :key="item.value"><strong>{{ item.label }}：</strong>{{ item.description }}</p>
      </div>
    </UiHoverDetails>
    <UiButton v-if="modelValue" size="small" :disabled="disabled" @click="$emit('settings')">评分设置</UiButton>
  </div>
</template>
<script setup>
import { ref } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiHoverDetails from '@/components/ui/UiHoverDetails.vue'
import UiPopover from '@/components/ui/UiPopover.vue'
import UiSegmentedControl from '@/components/ui/UiSegmentedControl.vue'

defineProps({ modelValue: Boolean, disabled: Boolean })
defineEmits(['update:modelValue', 'settings'])
const options = [
  { value: 'miao', label: '喵喵评分', description: '基于角色词条权重，评价圣遗物的词条质量。' },
  { value: 'dynamic', label: '新评分', description: '基于实际伤害计算与合法参照配装，评价圣遗物的实际收益和提升空间。' },
]
const helpLabel = '两种圣遗物评分的区别'
const helpOpen = ref(false)
</script>
<style scoped>
.artifact-score-mode{display:flex;align-items:center;gap:8px;flex-wrap:wrap}
.artifact-score-mode :deep(button:disabled) { opacity: .5; cursor: default; }
.score-help-trigger { display: inline-flex; }
.score-help-button[data-slot="button"] { width: 26px; height: 26px; min-height: 26px; padding: 0; border-radius: 50%; color: var(--cx-dim); }
.score-help-button:hover { color: var(--cx-gold); }
.score-help-text { display: grid; gap: 8px; font-size: 13px; line-height: 1.6; }
.score-help-text p { margin: 0; }
</style>
