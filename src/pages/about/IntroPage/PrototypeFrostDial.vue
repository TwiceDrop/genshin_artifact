<!-- PROTOTYPE：代替星盘的“霜月法阵”。月相环、冰晶、轨道光点，颜色读欢迎页变量。 -->
<template>
    <svg class="frost-dial" viewBox="-500 -500 1000 1000" aria-hidden="true">
        <circle r="486" class="fd-line fd-faint" />
        <circle r="470" class="fd-line fd-beads" />

        <!-- 月相环：新月到满月再回来 -->
        <g class="fd-turn" style="--s: 160s">
            <circle r="440" class="fd-pivot" />
            <g v-for="p in phases" :key="p.angle" :transform="`rotate(${p.angle}) translate(0 -428)`">
                <circle r="21" class="fd-line fd-faint" />
                <path :d="p.d" class="fd-fill" />
            </g>
        </g>
        <circle r="388" class="fd-line" />

        <!-- 六重冰晶 -->
        <g class="fd-turn fd-reverse fd-glow" style="--s: 120s">
            <circle r="380" class="fd-pivot" />
            <g v-for="n in 6" :key="n" :transform="`rotate(${n * 60})`">
                <path :d="branch" class="fd-line fd-strong" />
                <path d="M0 -376 L13 -354 L0 -332 L-13 -354 Z" class="fd-fill" />
            </g>
            <path :d="hexagon(250)" class="fd-line" />
            <path :d="hexagon(150, 30)" class="fd-line fd-strong" />
        </g>

        <!-- 两组交错的六边形 -->
        <g class="fd-turn" style="--s: 90s">
            <circle r="320" class="fd-pivot" />
            <path :d="hexagon(318)" class="fd-line fd-faint" />
            <path :d="hexagon(318, 30)" class="fd-line fd-faint" />
        </g>

        <!-- 轨道和彗尾光点 -->
        <g v-for="o in orbits" :key="o.r" :transform="`rotate(${o.tilt})`">
            <ellipse :rx="o.r" :ry="o.r * .36" class="fd-line fd-faint" />
            <ellipse :rx="o.r" :ry="o.r * .36" class="fd-comet" pathLength="100" :style="{ animationDuration: o.time + 's' }" />
        </g>
        <circle r="112" class="fd-line fd-strong" />
        <circle r="96" class="fd-line fd-beads" />
    </svg>
</template>

<script setup lang="ts">
const R = 15
// 月相：右半圆加一条明暗交界的椭圆弧；k 从 -1（新月）到 1（满月）
const phases = Array.from({ length: 12 }, (_, i) => {
    const t = i / 12
    const k = -Math.cos(t * Math.PI * 2)
    const side = t <= .5 ? 1 : 0
    const d = `M0 ${-R} A${R} ${R} 0 0 ${side} 0 ${R} A${(Math.abs(k) * R).toFixed(1)} ${R} 0 0 ${(k > 0 ? side : 1 - side)} 0 ${-R}Z`
    return { angle: i * 30, d }
})
const branch = 'M0 -112V-376 M0 -190L52 -242 M0 -190L-52 -242 M0 -250L40 -290 M0 -250L-40 -290 M0 -306L26 -332 M0 -306L-26 -332'
function hexagon(r: number, turn = 0) {
    const points = Array.from({ length: 6 }, (_, i) => {
        const a = (i * 60 + turn) * Math.PI / 180
        return `${(Math.sin(a) * r).toFixed(1)} ${(-Math.cos(a) * r).toFixed(1)}`
    })
    return `M${points.join('L')}Z`
}
const orbits = [{ r: 458, tilt: -18, time: 9 }, { r: 410, tilt: 42, time: 13 }]
</script>

<style>
.frost-dial { position:absolute; aspect-ratio:1; translate:-50% -50%; overflow:visible; }
.frost-dial .fd-line { fill:none; stroke:var(--wl-gold-stroke); stroke-width:1.3; }
.frost-dial .fd-faint { stroke:var(--wl-gold-faint); }
.frost-dial .fd-strong { stroke:var(--wl-gold); stroke-width:2.2; stroke-linecap:round; }
.frost-dial .fd-beads { stroke-dasharray:1 13; stroke-width:4; stroke-linecap:round; }
.frost-dial .fd-fill { fill:var(--wl-gold); }
.frost-dial .fd-pivot { fill:none; stroke:none; }
.frost-dial .fd-glow { filter:drop-shadow(0 0 9px var(--wl-gold)); }
.frost-dial .fd-turn { transform-box:fill-box; transform-origin:center; animation:fd-spin var(--s) linear infinite; }
.frost-dial .fd-reverse { animation-direction:reverse; }
.frost-dial .fd-comet { fill:none; stroke:var(--wl-letter); stroke-width:3.5; stroke-linecap:round; stroke-dasharray:6 94; filter:drop-shadow(0 0 8px var(--wl-gold)); animation:fd-run linear infinite; }
@keyframes fd-spin { to { transform:rotate(360deg) } }
@keyframes fd-run { to { stroke-dashoffset:-100 } }
@media (prefers-reduced-motion:reduce) { .frost-dial .fd-turn, .frost-dial .fd-comet { animation:none } }
</style>
