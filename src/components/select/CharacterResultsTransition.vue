<template>
    <Transition name="character-results" :css="enabled" appear @leave="removePreviousResults">
        <slot />
    </Transition>
</template>

<script setup lang="ts">
withDefaults(defineProps<{ enabled?: boolean }>(), { enabled: true })

function removePreviousResults(_element: Element, done: () => void) {
    // Measure the new results without the previous grid in the layout.
    done()
}
</script>

<style>
@media (prefers-reduced-motion: no-preference) {
    .character-results-enter-active { transition: opacity 150ms ease-out, transform 150ms ease-out; }
    .character-results-enter-from { opacity: 0; transform: translateY(6px); }
}
</style>
