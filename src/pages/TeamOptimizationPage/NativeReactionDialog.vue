<template>
 <TeamDialog :model-value="true" title="逐段反应" viewport width="min(780px,95vw)" @update:model-value="!$event && emit('close')">
  <p v-if="error" class="team-inline-error" role="alert">{{ error }}</p>
  <simple-loading v-if="busy && !rows.length" />
  <div v-else-if="!rows.length" class="team-data-empty">暂无数据</div>
  <section v-for="row in rows" :key="row.part" class="reaction-segment">
   <header v-if="row.at">
    <strong>{{ labels[row.role] }} · 第{{ row.ordinal }}段</strong>
    <span>{{ colors[row.element] }} · {{ seconds(row.at.time) }}s</span>
   </header>
   <header v-else><strong>{{ row.part }}</strong></header>
   <div>
    <UiCheckbox v-for="option in row.options" :key="choiceKey(option)"
     :model-value="row.chosen.some(item => choiceKey(item) === choiceKey(option))"
     :label="reactionLabel(option)" @update:model-value="change(row.part,option,$event)">
     {{ reactionLabel(option) }}
    </UiCheckbox>
   </div>
  </section>
  <template #footer>
   <div class="team-dialog-actions">
    <UiButton @click="emit('close')">取消</UiButton>
    <UiButton variant="primary" :disabled="busy || (!!error && !removedOnly)" @click="emit('apply',selections)">完成</UiButton>
   </div>
  </template>
 </TeamDialog>
</template>

<script setup>
import { computed, ref, shallowRef, watch } from 'vue'
import TeamDialog from './TeamDialog.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import SimpleLoading from '@/components/loading/SimpleLoading.vue'
import { characterData } from '@/assets/character'
import locale from '@/i18n/generated/zh-cn.json'
import { nativeRequest } from '../../native/client.mjs'
import { nativeRotation } from '../../native/native-team.mjs'
import { colors, choiceKey, reactionLabel, reactionParts, updateReaction } from './native-axis.mjs'

const props = defineProps({axis:Object, characters:Array, action:String, freezable:Array})
const emit = defineEmits(['apply','close'])
const labels = computed(() => props.characters.map(c => locale[characterData[c.name].nameLocale]))
const seconds = ticks => Number((ticks/3000).toFixed(3))
const compiled = shallowRef(null), error = ref(''), busy = ref(true)
const selections = ref(JSON.parse(JSON.stringify(props.axis.selections)))
const rows = computed(() => reactionParts(compiled.value, props.action, selections.value))
// Moving one infusion can invalidate choices on several actions at once.
// Allow a strict removal to reach the draft while the full preview still fails.
function selectedKeys(list) {
 return new Set(list.filter(row => row.action === props.action).flatMap(row =>
  row.reactions.map(reaction => choiceKey([row.part, reaction]))
 ))
}
const removedOnly = computed(() => {
 const saved = selectedKeys(props.axis.selections)
 const next = selectedKeys(selections.value)
 return next.size < saved.size && [...next].every(key => saved.has(key))
})
function change(part, option, checked) {
 selections.value = updateReaction(selections.value, props.action, part, option, checked)
}

watch(selections, async (value, previous, onCleanup) => {
 const task = new AbortController()
 onCleanup(() => task.abort())
 busy.value = true
 error.value = ''
 try {
  const rotation = nativeRotation({...props.axis,selections:value},props.characters,props.freezable)
  const data = await nativeRequest({operation:'rotation',rotation:JSON.parse(JSON.stringify(rotation))},{signal:task.signal})
  if (!task.signal.aborted) compiled.value = data
 } catch (reason) {
  if (!task.signal.aborted) {console.error(reason);error.value=reason.message}
 } finally {
  if (!task.signal.aborted) busy.value=false
 }
},{immediate:true})
</script>

<style scoped>
.reaction-segment { padding: 14px 0; border-bottom: 1px solid var(--cx-step-2); }
.reaction-segment header { display:flex; align-items:center; justify-content:space-between; gap:8px; flex-wrap:wrap; font-size:14px; }
.reaction-segment header span { color:var(--cx-dim); font-variant-numeric:tabular-nums; }
.reaction-segment > div { display:flex; flex-wrap:wrap; gap:8px 20px; margin-top:8px; }
.reaction-segment :deep(.check-label) { min-height:32px; }
</style>
