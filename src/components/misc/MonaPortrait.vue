<template>
    <span class="mona-portrait">
        <img :src="portrait" alt="" />
    </span>
</template>

<script setup>
import portrait from "@/images/misc/app-icon.png"
</script>

<style lang="scss" scoped>
// 尺寸由使用方给 .mona-portrait 设置宽高
.mona-portrait {
    display: block;
    border-radius: 50%;
    overflow: hidden;

    img {
        display: block;
        width: 100%;
        height: 100%;
        object-fit: cover;
    }
}
</style>
