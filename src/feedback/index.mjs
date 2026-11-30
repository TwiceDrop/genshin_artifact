// Player feedback from the app. MONA_FEEDBACK_URL is set at build time; when it is empty the entry is hidden
// and nothing can be sent. Only what the player typed or picked is sent, plus version, platform and patch number.
import { CapacitorHttp } from '@capacitor/core'
import { isNative } from '../platform/native.mjs'
import { activePatch } from '../platform/patch-info.mjs'
import { desktopFeedbackSender, nativeFeedbackSender } from '../platform/feedback-transport.mjs'

const endpoint = process.env.MONA_FEEDBACK_URL
export const feedbackAvailable = Boolean(endpoint)

const send = isNative ? nativeFeedbackSender(endpoint, options => CapacitorHttp.request(options)) : desktopFeedbackSender(endpoint)

const base64 = file => new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(reader.result.slice(reader.result.indexOf(',') + 1))
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(file)
})

export async function sendFeedback({ category, description, expected, contact, screenshots, debug }) {
    const patch = activePatch.value
    return send({
        category, description, expected, contact,
        version: process.env.MONA_VERSION, platform: isNative ? 'android' : 'windows', ...(patch ? { patch: String(patch) } : {}),
        screenshots: await Promise.all(screenshots.map(async file => ({ name: file.name, type: file.type, data: await base64(file) }))),
        ...(debug ? { debug: { name: debug.name, data: await base64(debug) } } : {}),
    })
}
