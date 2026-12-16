import "./styles/color-mode.mjs";
import "./styles/mona-theme.css";
import "./styles/brand-font.css";
import "./styles/welcome-palette.css";
import "./styles/content-theme.css";
import "./styles/global.scss";
import "./styles/select.css";
import './styles/mobile.scss'

import { createApp } from 'vue'
import { Capacitor, registerPlugin } from '@capacitor/core'
import { accountProtection } from './store/account-protection.mjs'
import backend from './store/backend'
import AccountRecovery from './pages/AccountRecovery.vue'

function showRecovery(error: unknown) {
    console.error('Android account protection', error)
    window.monaApp?.unmount()
    createApp(AccountRecovery).mount('#app')
}

// Router and store imports initialize accounts and subscribe to cloud mutations.
accountProtection.start(
    Capacitor.getPlatform() === 'android' ? registerPlugin('AccountVault') : null,
    () => backend.captureWebAccounts(),
    async () => (await import('./mount-application')).mount(),
    showRecovery
).catch(console.error)
