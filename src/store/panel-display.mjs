import {computed, ref} from 'vue'

const storageKey = 'mona_panel_display'
export const panelDisplay = ref(localStorage.getItem(storageKey) ?? 'game')
export const showGamePanel = computed(() => panelDisplay.value === 'game')

export function setPanelDisplay(mode) {
    localStorage.setItem(storageKey, mode)
    panelDisplay.value = mode
}
