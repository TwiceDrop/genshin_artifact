import { accountProtection } from './store/account-protection.mjs'
import router from "./router/router"

import { createApp, h } from 'vue'
import {chartTheme} from './styles/color-mode.mjs'

import App from './App.vue'
import {initI18n} from "@/i18n/i18n"
import {installUsageStats} from "@/usage-stats/index.mjs"

declare global {
    interface Window {
        monaApp: any
    }
}

export async function mount() {
    const monaApp = createApp({
        render: () => h(App)
    })

    // i18n
    await initI18n()

    // vue router
    monaApp.provide('ecTheme', chartTheme)
    monaApp.use(router)
    installUsageStats(router)

    if (accountProtection.blocked) return
    monaApp.mount("#app")

    window.monaApp = monaApp;
}



console.log(`／ ￣￣ ＼
|  ー  ー \\   /￣￣￣￣￣￣￣￣￣￣￣\\
|   ◉  ◉ |  /                       \\
\\     ▱  / ∠    神里绫华天下第一    /
 ＼      イ   \\                      /
／       ＼    \\____________________/
/  |       \\ \\
|  |        | |
|    |               | |`);

// import { listen, emit } from "@tauri-apps/api/event"
//
// (async function () {
//     const unlisten = await listen("test", event => {
//         console.log(event)
//     })
//
//     emit("yas-scan", {
//         min_star: 5
//     })
// })()
