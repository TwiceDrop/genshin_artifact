<!-- PROTOTYPE：首次打开的开场动画，结束后露出真实欢迎页。 -->
<template>
    <teleport to="body">
        <div class="frost-opening" @click="emit('done')">
            <div class="old"><astrolabe-dial class="old-dial" /><b>莫娜占卜铺</b></div>
            <p class="words"><span v-for="(c, i) in line" :key="i" :style="{ '--i': i }">{{ c }}</span></p>
        </div>
    </teleport>
</template>
<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'
import AstrolabeDial from './AstrolabeDial.vue'
const emit = defineEmits<{ (e: 'done'): void }>()
const line = [...'星幕既落，霜月初升。']
let timer = 0
onMounted(() => { timer = window.setTimeout(() => emit('done'), 5600) })
onBeforeUnmount(() => window.clearTimeout(timer))
</script>
<style>
.frost-opening { --fo-night:#191825; --fo-ice:#9AD8F0; --fo-violet:#8275AD; --fo-old:#f0cf86; --fo-moon:#eef8ff; --fo-halo:#6ab8ff; position:fixed; inset:0; z-index:5000; background-color:var(--fo-night); overflow:hidden; cursor:pointer; animation:fo-leave .8s 4.8s ease forwards; }
.frost-opening .old { --wl-gold:#e2c078; --wl-gold-stroke:rgba(226,192,120,.5); --wl-gold-faint:rgba(226,192,120,.2); position:absolute; inset:0; display:grid; place-items:center; animation:fo-old 2.4s ease forwards; }
.frost-opening .old > * { grid-area:1/1; }
.frost-opening .old-dial { width:min(86vmin,700px); height:min(86vmin,700px); animation:fo-dial 2.4s ease-in forwards; }
.frost-opening .old b { font:400 clamp(44px,10vw,120px)/1 "Mona Brand",KaiTi,serif; color:var(--fo-old); white-space:nowrap; animation:fo-melt 2.4s ease forwards; }
.frost-opening .words { position:absolute; inset:0; margin:0; display:flex; align-items:center; justify-content:center; font:400 clamp(22px,4.4vw,52px)/1 KaiTi,STKaiti,serif; color:var(--fo-moon); text-shadow:0 0 18px var(--fo-halo); white-space:nowrap; }
.frost-opening .words span { opacity:0; padding:0 .08em; animation:fo-char .5s ease forwards; animation-delay:calc(2.3s + var(--i) * .11s); }
@keyframes fo-old { 0% {opacity:0} 18%,55% {opacity:1} 100% {opacity:0} }
@keyframes fo-melt { 0%,50% {filter:blur(0);letter-spacing:.04em} 100% {filter:blur(18px);letter-spacing:.5em} }
@keyframes fo-dial { to { transform:rotate(70deg) scale(1.5) } }
@keyframes fo-char { from {opacity:0;transform:translateY(14px);filter:blur(6px)} to {opacity:1;transform:none;filter:none} }
@keyframes fo-leave { to { opacity:0; visibility:hidden } }
@media (prefers-reduced-motion:reduce) { .frost-opening { display:none } }
</style>
