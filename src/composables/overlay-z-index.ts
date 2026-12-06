import { ref, watch, type WatchSource } from 'vue'

let overlayZIndex = 2000

export function useOverlayZIndex(open: WatchSource<boolean>) {
    const zIndex = ref<number>()
    // Portalled overlays share opening order across component types.
    watch(open, visible => {
        if (visible) zIndex.value = ++overlayZIndex
    }, { immediate: true })
    return zIndex
}
