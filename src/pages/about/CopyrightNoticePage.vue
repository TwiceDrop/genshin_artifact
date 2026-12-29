<template>
    <main class="copyright-notice cx-scope cx-page-frame" aria-labelledby="copyright-notice-title">
        <header class="notice-heading">
            <h1 id="copyright-notice-title">{{ title }}</h1>
            <p>{{ introduction }}</p>
        </header>

        <div class="notice-layout">
            <nav class="notice-toc" :aria-label="contentsLabel">
                <h2>{{ contentsLabel }}</h2>
                <ul>
                    <li v-for="section in sections" :key="section.id">
                        <UiButton size="small" @click="jumpToSection(section.id)">{{ section.title }}</UiButton>
                    </li>
                </ul>
            </nav>

            <article class="notice-article">
                <section v-for="section in sections" :key="section.id" :aria-labelledby="section.id">
                    <h2 :id="section.id" tabindex="-1">{{ section.title }}</h2>
                    <p v-for="paragraph in section.paragraphs" :key="paragraph">{{ paragraph }}</p>
                    <ul v-if="section.links || section.policies" class="notice-links">
                        <li v-for="link in section.links" :key="link.href">
                            <a :href="link.href" target="_blank" rel="noopener">{{ link.label }}</a>
                        </li>
                        <template v-if="section.policies">
                            <li><button type="button" @click="legalDocument = 'terms'">用户协议</button></li>
                            <li><button type="button" @click="legalDocument = 'privacy'">隐私政策</button></li>
                        </template>
                    </ul>
                </section>
            </article>
        </div>
        <OnlineLegalDialog v-if="!streamerEdition" v-model:document="legalDocument" />
    </main>
</template>

<script setup lang="ts">
import { onDeactivated, ref } from 'vue'
import OnlineLegalDialog from '@/components/misc/OnlineLegalDialog.vue'
import UiButton from '@/components/ui/UiButton.vue'

interface NoticeSection {
    id: string
    title: string
    paragraphs: string[]
    links?: { href: string, label: string }[]
    policies?: boolean
}

const legalDocument = ref<'terms' | 'privacy' | null>(null)
onDeactivated(() => { legalDocument.value = null })
const webTitle = process.env.MONA_TITLE
const title = '版权与免责声明'
const introduction = `${webTitle}是玩家开发与维护的《原神》圣遗物配装与伤害计算工具。`
const contentsLabel = '本页目录'
const projectUrl = 'https://github.com/TwiceDrop/genshin_artifact'
const streamerEdition = process.env.MONA_STREAMER_EDITION
const sections: NoticeSection[] = [
    {
        id: 'copyright-unofficial',
        title: '非官方作品',
        paragraphs: [`${webTitle}与米哈游及《原神》官方无隶属或合作关系。本工具的内容和计算结果不代表官方立场。`],
    },
    {
        id: 'copyright-assets',
        title: '游戏素材与商标',
        paragraphs: ['工具中使用的《原神》名称、角色图像、装备图标和游戏文本等内容，相关权利归米哈游及相应权利人所有。',
            '这些资料用于识别角色与装备、展示配装及说明计算。'],
    },
    {
        id: 'copyright-license',
        title: '项目代码许可',
        paragraphs: ['适用 MIT 许可证的项目代码按仓库所附许可证使用。', '游戏素材、商标及第三方内容适用各自的权利声明或许可。'],
        links: [{ href: `${projectUrl}/blob/main/LICENSE`, label: '查看 MIT 许可证' }],
    },
    {
        id: 'copyright-calculations',
        title: '计算结果',
        paragraphs: ['伤害、评分和配装结果会随游戏版本、输入条件和计算模型变化，仅供参考，以游戏内实际表现为准。'],
    },
    {
        id: 'copyright-privacy',
        title: '存档与隐私',
        paragraphs: ['离线模式可在本机使用计算功能，在线账号可用于同步配装档案。',
            '关于数据保存、同步和使用统计，请参阅现有《用户协议》和《隐私政策》。'],
        policies: true,
    },
    {
        id: 'copyright-feedback',
        title: '问题与权利反馈',
        paragraphs: ['计算或界面问题、素材权属问题，均可通过项目反馈渠道联系维护者。',
            '涉及权属时，请说明相关内容的位置和权属依据。公开反馈请勿附带 Cookie、登录凭据或未脱敏存档。'],
        links: [{ href: `${projectUrl}/issues`, label: 'GitHub Issues' }],
    },
].filter(section => !streamerEdition || !['copyright-privacy', 'copyright-feedback'].includes(section.id))

function jumpToSection(id: string) {
    const heading = document.getElementById(id)
    heading?.focus({ preventScroll: true })
    heading?.scrollIntoView({ block: 'start' })
}
</script>

<style scoped>
.copyright-notice { max-width: 1120px; margin-inline: auto; padding: clamp(16px, 4vw, 48px); }
.notice-heading { max-width: 46rem; margin-bottom: clamp(20px, 4vw, 32px); }
.notice-heading h1 { margin: 0; font-size: clamp(24px, 4vw, 34px); line-height: 1.25; }
.notice-heading p { margin: 12px 0 0; color: var(--cx-dim); line-height: 1.75; }
.notice-layout { display: grid; grid-template-columns: minmax(9rem, 11rem) minmax(0, 1fr); gap: clamp(16px, 3vw, 32px); }
.notice-toc { position: sticky; top: 24px; align-self: start; }
.notice-toc h2 { margin: 0 0 8px; padding-inline: 10px; color: var(--cx-dim); font-size: 13px; }
.notice-toc ul, .notice-links { margin: 0; padding: 0; list-style: none; }
.notice-toc ul { display: grid; gap: 4px; }
.notice-toc button { width: 100%; justify-content: flex-start; border-color: transparent; background: transparent; }
.notice-article { padding: clamp(16px, 3vw, 36px); border: 1px solid var(--cx-step-2); border-radius: var(--cx-radius); background: var(--cx-card); }
.notice-article section + section { margin-top: 24px; padding-top: 24px; border-top: 1px solid var(--cx-step-2); }
.notice-article h2 { margin: 0 0 10px; font-size: 18px; line-height: 1.45; scroll-margin-top: 72px; }
.notice-article p { max-width: 46rem; margin: 0; line-height: 1.8; }
.notice-article p + p { margin-top: 8px; }
.notice-links { display: flex; flex-wrap: wrap; gap: 6px 18px; margin-top: 12px; }
.notice-links :is(a, button) { color: var(--cx-gold); text-decoration: underline; text-underline-offset: 3px; }
.notice-links button { padding: 0; border: 0; background: none; font: inherit; cursor: pointer; }
.notice-article h2:focus-visible, .notice-links :is(a, button):focus-visible { outline: 2px solid var(--cx-gold); outline-offset: 3px; }

@media (max-width: 860px) {
    .notice-layout { grid-template-columns: minmax(0, 1fr); }
    .notice-toc { position: static; }
    .notice-toc ul { display: flex; flex-wrap: wrap; }
}
</style>
