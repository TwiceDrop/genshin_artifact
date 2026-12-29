import "./styles/color-mode.mjs";
import "./styles/mona-theme.css";
import "./styles/brand-font.css";
import "./styles/welcome-palette.css";
import "./styles/content-theme.css";
import "./styles/global.scss";
import "./styles/select.css";
import './styles/mobile.scss'

import { Capacitor, registerPlugin } from '@capacitor/core'
import { accountProtection } from './store/account-protection.mjs'
import { androidAccountVault } from './platform/android-text.mjs'
import backend from './store/backend'
import { startFeatureControl } from './platform/feature-control.mjs'

if (!process.env.MONA_STREAMER_EDITION) startFeatureControl({
    platform: Capacitor.getPlatform() === 'android' ? 'android' : 'windows',
    version: process.env.MONA_UPDATE_VERSION,
})

// Router and store imports initialize accounts and subscribe to cloud mutations.
accountProtection.start(
    Capacitor.getPlatform() === 'android' ? androidAccountVault(registerPlugin('AccountVault')) : null,
    () => backend.captureWebAccounts(),
    async () => (await import('./mount-application')).mount(),
    (error: unknown) => console.error('Android account protection', error)
).catch(console.error)
