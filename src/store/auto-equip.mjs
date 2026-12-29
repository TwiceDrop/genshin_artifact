import { ref } from 'vue'

const key = 'mona_streamer_auto_equip'
export const autoEquipVisible = ref(!process.env.MONA_STREAMER_EDITION || localStorage.getItem(key) === 'true')

export function setAutoEquipVisible(visible) {
    localStorage.setItem(key, String(visible))
    autoEquipVisible.value = visible
}
