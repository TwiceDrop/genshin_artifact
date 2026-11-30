<!-- PROTOTYPE：配色切换条，不属于设计本身。 -->
<template>
    <teleport to="body">
        <div class="proto-bar" @click.stop>
            <button type="button" aria-label="上一套" @click="step(-1)">←</button>
            <span>{{ current.toUpperCase() }} · {{ names[current] }}</span>
            <button type="button" aria-label="下一套" @click="step(1)">→</button>
            <button type="button" @click="emit('layout', layouts[(layouts.indexOf(layout) + 1) % layouts.length])">版式：{{ layoutNames[layout] }}</button>
            <button type="button" @click="emit('font', fonts[(fonts.indexOf(font) + 1) % fonts.length])">字体：{{ fontNames[font] }}</button>
            <button type="button" @click="emit('accent', accents[(accents.indexOf(accent) + 1) % accents.length])">点缀：{{ accentNames[accent] }}</button>
            <button type="button" @click="emit('replay')">重播开场</button>
        </div>
    </teleport>
</template>
<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'
const props = defineProps<{ current: string; layout: string; font: string; accent: string }>()
const accentNames: Record<string, string> = { ice: '霜蓝', teal: '月光青', blue: '钴蓝', red: '原来的红' }
const accents = Object.keys(accentNames)
const fontNames: Record<string, string> = { longcang: '龙藏体', xiaowei: '站酷小薇', zhimang: '志莽行书', songti: '思源宋体' }
const fonts = Object.keys(fontNames)
const layoutNames: Record<string, string> = { side: '侧立', moon: '月中', logo: '只用头像' }
const layouts = Object.keys(layoutNames)
const emit = defineEmits<{ (e: 'change' | 'layout' | 'font' | 'accent', v: string): void; (e: 'replay'): void }>()
const names: Record<string, string> = { d: '新色板·深', e: '新色板·浅', a: '极光夜', b: '钴蓝满月', c: '霜昼', o: '现在的金色' }
const keys = Object.keys(names)
const step = (d: number) => emit('change', keys[(keys.indexOf(props.current) + d + keys.length) % keys.length])
const onKey = (e: KeyboardEvent) => {
    if ((e.target as HTMLElement).closest('input,textarea,[contenteditable]')) return
    if (e.key === 'ArrowLeft') step(-1); else if (e.key === 'ArrowRight') step(1)
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
</script>
<style>
.proto-bar { --pb:#ffd400; --pi:#000; max-width:100vw; overflow-x:auto; position:fixed; left:50%; bottom:6px; translate:-50% 0; z-index:4000; display:flex; align-items:center; gap:8px; padding:5px 10px; border-radius:999px; background:#000; border:2px solid #ffd400; box-shadow:0 6px 24px #0008; white-space:nowrap; font:13px system-ui; }
.proto-bar span { color:#fff; min-width:108px; text-align:center; }
.proto-bar button { border:0; border-radius:999px; padding:4px 10px; background-color:var(--pb); color:var(--pi); cursor:pointer; font:inherit; }
@media (max-width:767px) { .proto-bar { bottom:calc(66px + env(safe-area-inset-bottom)) } }
</style>
