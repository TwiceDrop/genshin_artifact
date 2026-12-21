// Use Tauri's CommonJS export in Vue CLI. The production ESM tree shaker
// otherwise drops the Resource class but leaves its private field initializer.
const { Channel, invoke, isTauri } = require('@tauri-apps/api/core')

module.exports = {
    isTauri,
    loadout: (action, options) => invoke('kuutar_loadout', { action, ...options }),
    devices: () => invoke('kuutar_devices'),
    cancel: id => invoke('kuutar_cancel', { id }),
    async open(notify) {
        const progress = new Channel(notify)
        return { run: job => invoke('kuutar_calculate', { ...job, progress }) }
    },
}
