import NewArtifactPlanPage from "@page/NewArtifactPlanPage"
import ArtifactsPage from "@page/ArtifactsPage"
import AccountPage from "@page/AccountPage"
import SetupPage from "@page/SetupPage"

import { createRouter, createWebHashHistory, createWebHistory } from "vue-router"
import {getRepo} from "@/api/repo"
import {importWarehouseFile} from "@/import/warehouse-file"
import {legacyArtifactShareDialogs} from "@/import/legacy-artifact-share-dialogs"
import {useArtifactStore} from "@/store/pinia/artifact"
import {accountReady} from "@/store/pinia/account"
import {followCloudSession, needsLogin} from "@/platform/login-gate.mjs"
import {accountProtection} from "@/store/account-protection.mjs"
import {profileSync} from "@/cloud/profile-sync"

const IntroPage = () => import(/* webpackChunkName: "intro-page" */ "@page/about/IntroPage")
const ExportToolPage = () => import(/* webpackChunkName: "help-page" */ "@page/helps/ExportToolPage")
const KumiPage = () => import (/* webpackChunkName: "kumi-page" */ "@page/KumiPage")


const webName = process.env.MONA_TITLE;

// Both calculators read the account, inventory and saved presets on entry.
// The native page can mount before IndexedDB has returned those records.
const loadCalculationAccount = () => accountReady

const routes = [
    { path: '/calculation-history', component: () => import('@page/CalculationHistoryPage.vue'), meta: { title: '历史记录' } },
    { path: '/uid-data', component: () => import('@page/UidDataPage.vue'), meta: { title: '角色' } },
    {
        path: "/setup",
        component: SetupPage,
        name: "setup",
        meta: {
            title: "设置"
        }
    },
    {
        path: "/artifacts-kumi",
        component: KumiPage,
        meta: {
            title: "圣遗物套装",
            keepAlive: true,
        }
    },
    {
        path: "/dsl-management",
        component: () => import("@page/DslManagementPage.vue"),
        meta: { title: "kuutar_dsl 管理" },
    },
    {
        path: "/help/export-tools",
        component: ExportToolPage,
        meta: {
            title: "导出工具汇总",
        }
    },
    {
        path: "/copyright",
        name: "copyright",
        component: () => import("@page/about/CopyrightNoticePage.vue"),
        meta: { title: "版权与免责声明" },
    },
    {
        path: "/intro",
        component: IntroPage,
        alias: "/",
        name: "home",
        meta: {
            title: "首页",
        }
    },
    {
        path: "/account",
        component: AccountPage,
        name: "account",
        meta: {
            keepAlive: true,
            title: "账号",
        }
    },
    {
        path: "/artifacts",
        component: ArtifactsPage,
        name: "artifact",
        meta: {
            keepAlive: true,
            title: "圣遗物",
        }
    },
    {
        path: "/calculate",
        name: "calculate",
        component: NewArtifactPlanPage,
        beforeEnter: loadCalculationAccount,
        meta: {
            keepAlive: true,
            title: "霜月工坊计算器",
        }
    },
    {
        path: "/tomodachi",
        redirect: { name: "home" },
    },
    {
        path: "/presets",
        redirect: "/uid-data",
    },
]

if (process.env.MONA_STREAMER_EDITION) {
    routes.push({ path: "/:pathMatch(.*)*", redirect: { name: "home" } })
} else {
    routes.push(
        {
            path: "/credits",
            name: "credits",
            component: () => import("@page/about/CreditsPage.vue"),
            meta: { title: "感谢名单" },
        },
        {
            path: "/online-account",
            component: () => import(/* webpackChunkName: "online-account-page" */ "@page/OnlineAccountPage/OnlineAccountPage.vue"),
            name: "online-account",
            meta: {
                title: "账户管理与同步",
            }
        },
        {
            path: "/team-optimization",
            component: () => import("@page/TeamOptimizationPage"),
            beforeEnter: loadCalculationAccount,
            meta: {
                title: "整队优化",
                keepAlive: true,
            }
        },
        { path: '/feedback', component: () => import(/* webpackChunkName: "feedback-page" */ '@page/FeedbackPage.vue'), meta: { title: '反馈' } },
        {
            path: "/login",
            component: () => import(/* webpackChunkName: "login-page" */ "@page/LoginPage/LoginPage.vue"),
            name: "login",
            meta: {
                title: "登录",
                bare: true,
            }
        },
    )
}

const router = createRouter({
    routes,
    scrollBehavior(to, from, savedPosition) {
        if (savedPosition) return savedPosition
        if (to.path !== from.path && !to.hash) return { left: 0, top: 0 }
    },
    history: process.env.MONA_ROUTE_MODE === "hash" ? createWebHashHistory() : createWebHistory()
})

router.beforeEach((to, from, next) => {
    if (to.meta.title) {
        document.title = to.meta.title;
    }

    const title = to.meta.title
    document.title = `${title} | ${webName} ${process.env.MONA_VERSION}`

    next();
})

if (!process.env.MONA_STREAMER_EDITION) {
    // 第一次跳转先过登录门：没登录、也没选过离线模式时先到登录页，之后进入首页。
    // 分享链接导入（/import）不拦。
    let loginChecked = false
    // 云档案同步跟随登录状态（已登录时启动、退出后停止），打开软件后开始跟随，不阻塞跳转
    let syncFollowed = false
    router.beforeEach(() => {
        if (!syncFollowed && !accountProtection.blocked) { syncFollowed = true; followCloudSession(profileSync) }
        return true
    })
    router.beforeEach(async to => {
        if (accountProtection.blocked || loginChecked || to.name === "login" || to.path === "/import" || (to.name === 'setup' && to.hash === '#export-data')) return true
        loginChecked = true
        if (!(await needsLogin())) return true
        return { name: "login" }
    })

    router.beforeEach(async (to, from, next) => {
        if (to.path === "/import") {
            const artifactStore = useArtifactStore()
            const type = to.query["type"]
            const code = to.query["code"]

            if (type === "artifact" && code) {
                try {
                    const response = await getRepo(code)
                    if (response.status === 200) {
                        const contentStr = response.data.content
                        const content = JSON.parse(contentStr)

                        await accountReady
                        if (artifactStore.artifactsCount.value > 0) {
                            await legacyArtifactShareDialogs.confirm("检测到本地存在圣遗物，是否继续导入", "注意", {
                                confirmButtonText: "是",
                                cancelButtonText: "否",
                                type: "warning"
                            })
                        }
                        const result = await importWarehouseFile(content, content?.format !== 'GOOD', undefined, legacyArtifactShareDialogs)
                        if (result.warning) {
                            await legacyArtifactShareDialogs.alert(result.warning)
                        }
                    }
                } catch (e) {
                    if (e !== 'cancel' && e !== 'close') console.error('圣遗物分享链接导入失败', e)
                }

                // console.log("123")
                // setImmediate(() => {
                // redirect("artifact")
                next({ name: "artifact" })
            } else {
                next({ name: "home" })
            }
        } else {
            next()
        }
    })
}

export default router;
