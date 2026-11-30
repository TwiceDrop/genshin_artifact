<template>
    <div class="feedback-page cx-scope">
        <h2>反馈</h2>

        <section v-if="sentId" class="feedback-card sent" role="status">
            <p>已提交，反馈编号 <strong>#{{ sentId }}</strong></p>
            <div class="actions">
                <UiButton @click="copyId">{{ copied ? '已复制' : '复制编号' }}</UiButton>
                <UiButton variant="primary" @click="sentId = 0">再写一条</UiButton>
            </div>
        </section>

        <form v-else class="feedback-card" @submit.prevent="submit">
            <!-- 发送中整表禁用：成功后会清空表单，这期间补写的内容会丢 -->
            <fieldset class="fields" :disabled="sending">
            <div class="field">
                <span>问题类型</span>
                <UiSelect v-model="category" label="问题类型" :options="categoryOptions" />
            </div>
            <label class="field">
                <span>哪里不对</span>
                <UiTextarea v-model="description" rows="6" :maxlength="limits.descriptionMax" required />
            </label>
            <label class="field">
                <span>游戏里实际是多少（可不填）</span>
                <UiInput v-model="expected" :maxlength="limits.expectedMax" />
            </label>
            <label class="field">
                <span>联系方式（可不填）</span>
                <UiInput v-model="contact" :maxlength="limits.contactMax" autocomplete="off" />
            </label>

            <div class="field">
                <span>截图（可不填，最多 {{ limits.screenshots }} 张）</span>
                <ul v-if="screenshots.length" class="files">
                    <li v-for="(file, index) in screenshots" :key="index">
                        <span>{{ file.name }}</span>
                        <UiButton size="small" @click="screenshots.splice(index, 1)">移除</UiButton>
                    </li>
                </ul>
                <div>
                    <UiButton :disabled="screenshots.length >= limits.screenshots" @click="screenshotInput.click()">选择图片</UiButton>
                    <input ref="screenshotInput" type="file" :accept="screenshotTypes" multiple hidden @change="pickScreenshots" />
                </div>
            </div>

            <div class="field">
                <span>Debug 导出包（可不填）</span>
                <p class="hint">Debug 导出包里有这次计算用到的圣遗物数据。</p>
                <ul v-if="debug" class="files">
                    <li>
                        <span>{{ debug.name }}</span>
                        <UiButton size="small" @click="debug = null">移除</UiButton>
                    </li>
                </ul>
                <div>
                    <UiButton @click="debugInput.click()">选择文件</UiButton>
                    <input ref="debugInput" type="file" accept=".json,application/json" hidden @change="pickDebug" />
                </div>
            </div>

            </fieldset>

            <UiAlert v-if="error" tone="error">{{ error }}</UiAlert>
            <div class="actions">
                <span class="hint">会一起发送软件版本、平台和内容补丁号。</span>
                <UiButton type="submit" variant="primary" :loading="sending" :disabled="!ready">提交</UiButton>
            </div>
        </form>
    </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import UiAlert from '@/components/ui/UiAlert.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiTextarea from '@/components/ui/UiTextarea.vue'
import { feedbackAvailable, sendFeedback } from '@/feedback/index.mjs'
import { recordUsage } from '@/usage-stats/index.mjs'
import { FEEDBACK_CATEGORIES, FEEDBACK_LIMITS as limits, FEEDBACK_SCREENSHOT_TYPES } from '../../server/feedback-rules.mjs'

const categoryOptions = FEEDBACK_CATEGORIES.map(({ id, name }) => ({ value: id, label: name }))
const screenshotTypes = FEEDBACK_SCREENSHOT_TYPES.join(',')

const category = ref(FEEDBACK_CATEGORIES[0].id as string)
const description = ref('')
const expected = ref('')
const contact = ref('')
const screenshots = ref<File[]>([])
const debug = ref<File | null>(null)
const screenshotInput = ref()
const debugInput = ref()
const sending = ref(false)
const error = ref('')
const sentId = ref(0)
const copied = ref(false)
const ready = computed(() => feedbackAvailable && [...description.value.trim()].length >= limits.descriptionMin)

function takeFiles(event: Event) {
    const input = event.target as HTMLInputElement, files = Array.from(input.files || [])
    input.value = ''
    return files
}
const tooLarge = (file: File, bytes: number) => `${file.name} 超过 ${bytes / 1024 / 1024} MB`

function pickScreenshots(event: Event) {
    error.value = ''
    for (const file of takeFiles(event).slice(0, limits.screenshots - screenshots.value.length)) {
        if (file.size > limits.screenshotBytes) error.value = tooLarge(file, limits.screenshotBytes)
        else screenshots.value.push(file)
    }
}

function pickDebug(event: Event) {
    const [file] = takeFiles(event)
    if (!file) return
    error.value = file.size > limits.debugBytes ? tooLarge(file, limits.debugBytes) : ''
    if (!error.value) debug.value = file
}

async function submit() {
    if (!ready.value || sending.value) return
    sending.value = true
    error.value = ''
    try {
        const { id } = await sendFeedback({ category: category.value, description: description.value, expected: expected.value,
            contact: contact.value, screenshots: screenshots.value, debug: debug.value })
        sentId.value = id
        copied.value = false
        description.value = expected.value = ''
        screenshots.value = []
        debug.value = null
        recordUsage('action.feedback-submit')
    } catch (e: any) {
        // What was typed stays in the form; the Debug console keeps the full error.
        console.error('反馈提交失败', e)
        error.value = '提交失败：' + (e.message || String(e))
    } finally {
        sending.value = false
    }
}

async function copyId() {
    try {
        await navigator.clipboard.writeText(`#${sentId.value}`)
        copied.value = true
    } catch (e: any) {
        console.error('复制反馈编号失败', e)
    }
}
</script>

<style scoped lang="scss">
// 与设置页一致：颜色读 src/styles/content-theme.css 的 --cx-*
.feedback-page {
    box-sizing: border-box;
    min-height: calc(100vh - 48px);
    padding: 16px clamp(10px, 1.3vw, 18px) 18px;
    border-radius: var(--cx-radius);
    background: var(--cx-ground);
    color: var(--cx-letter);

    h2 {
        margin: 0 0 14px;
        font-size: 20px;
        font-weight: 700;
    }
}

.feedback-card {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 760px;
    padding: 16px 18px;
    border-radius: 16px;
    background: var(--cx-card);
}

.fields { display: contents; }

.field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 14px;
    font-weight: 600;

    :deep(.select-trigger) { align-self: flex-start; font-weight: 400; }
    :deep(.ui-input), :deep(.ui-textarea) { font-weight: 400; }
}

.hint { margin: 0; color: var(--cx-dim); font-size: 12px; font-weight: 400; }

.files {
    margin: 0;
    padding: 0;
    list-style: none;
    font-weight: 400;

    li {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
        padding: 4px 0;
    }

    span { min-width: 0; overflow-wrap: anywhere; }
}

.actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 10px;

    .hint { margin-inline-end: auto; }
}

.sent p { margin: 0; }
</style>
